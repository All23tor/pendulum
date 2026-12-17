use pendulum::{GRAVITY, double_pendulum::DoublePendulum, pendulum::Pendulum};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env,
    fs::File,
    hint::black_box,
    io::{BufWriter, Write},
    time::Instant,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const BENCHMARK_SCOPE: &str = "Instant measures identical-state resets, black_box initial/final states, integrator calls through a preselected function pointer, loop/count bookkeeping, and per-step finite-state checks. Stops at the first nonfinite state; effective_steps includes that failed attempted step, valid_steps excludes it. No energy, formatting, export, allocation, or JSON inside timing. Initial calibration (at most 12 blocks), one full-block warmup, and discarded short attempts are excluded from recorded samples and statistics. Calibration targets 1.5 times min_ms; each sample allows at most 12 retries with increased repetitions, bounded to one million integrations per block and u64 step counts. Only completed samples meeting min_ms enter statistics. Release compilation is required for performance comparisons.";

fn number(args: &mut BTreeMap<String, String>, name: &str, default: Option<f64>) -> Result<f64> {
    let value = match args.remove(name) {
        Some(value) => value.parse::<f64>()?,
        None => default.ok_or_else(|| format!("missing required {name}"))?,
    };
    if !value.is_finite() {
        return Err(format!("{name} must be finite").into());
    }
    Ok(value)
}

fn required(args: &mut BTreeMap<String, String>, name: &str) -> Result<String> {
    args.remove(name)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("missing required {name}").into())
}

fn step_count(value: f64, step: f64, name: &str, allow_zero: bool) -> Result<u64> {
    let ratio = value / step;
    let rounded = ratio.round();
    // Accept floating-point representation noise, never a substantial fractional step.
    let tolerance = (32.0 * f64::EPSILON * ratio.abs().max(1.0)).min(0.001);
    if !ratio.is_finite()
        || value < 0.0
        || rounded < if allow_zero { 0.0 } else { 1.0 }
        || rounded > 9_007_199_254_740_991.0
        || (ratio - rounded).abs() > tolerance
    {
        return Err(format!("{name} must be an exact {}integer multiple of --step (within floating-point tolerance)", if allow_zero { "nonnegative " } else { "positive " }).into());
    }
    Ok(rounded as u64)
}

trait Model: Copy {
    fn coordinates(&self) -> [f64; 4];
    fn energy(&self, mass: f64) -> f64;
    fn is_single() -> bool;
    fn finite(&self) -> bool {
        self.coordinates().iter().all(|x| x.is_finite())
    }
}

impl Model for Pendulum {
    fn coordinates(&self) -> [f64; 4] {
        [self.angle, self.angular_velocity, 0.0, 0.0]
    }
    fn energy(&self, mass: f64) -> f64 {
        Pendulum::energy(self, mass)
    }
    fn is_single() -> bool {
        true
    }
}

impl Model for DoublePendulum {
    fn coordinates(&self) -> [f64; 4] {
        [
            self.angle1,
            self.angular_velocity1,
            self.angle2,
            self.angular_velocity2,
        ]
    }
    fn energy(&self, _: f64) -> f64 {
        DoublePendulum::energy(self)
    }
    fn is_single() -> bool {
        false
    }
}

struct Run {
    step: f64,
    duration: f64,
    steps: u64,
    sample_steps: u64,
    mass: f64,
    energy_scale: f64,
    output: String,
    summary: String,
    benchmark_output: Option<String>,
    benchmark_duration: f64,
    benchmark_steps: u64,
    benchmark_samples: usize,
    benchmark_min_ms: f64,
}

fn row<M: Model>(out: &mut impl Write, time: f64, state: M, energy: f64) -> Result<()> {
    let [a, w, b, v] = state.coordinates();
    if M::is_single() {
        writeln!(out, "{time:.17e},{a:.17e},{w:.17e},,,{energy:.17e}")?;
    } else {
        writeln!(
            out,
            "{time:.17e},{a:.17e},{w:.17e},{b:.17e},{v:.17e},{energy:.17e}"
        )?;
    }
    Ok(())
}

struct Block {
    elapsed_ns: u128,
    repetitions: u64,
    effective_steps: u64,
    valid_steps: u64,
    reached_steps: u64,
    failed: bool,
}

fn timed_block<M: Model>(
    initial: M,
    advance: fn(&mut M, f64),
    run: &Run,
    repetitions: u64,
) -> Block {
    let mut block = Block {
        elapsed_ns: 0,
        repetitions: 0,
        effective_steps: 0,
        valid_steps: 0,
        reached_steps: 0,
        failed: false,
    };
    let start = Instant::now();
    'integrations: for _ in 0..repetitions {
        let mut state = black_box(initial);
        block.repetitions += 1;
        block.reached_steps = 0;
        for _ in 0..run.benchmark_steps {
            advance(&mut state, run.step);
            block.effective_steps += 1;
            if !state.finite() {
                black_box(state);
                block.failed = true;
                break 'integrations;
            }
            block.valid_steps += 1;
            block.reached_steps += 1;
        }
        black_box(state);
    }
    block.elapsed_ns = start.elapsed().as_nanos();
    block
}

fn benchmark<M: Model>(initial: M, advance: fn(&mut M, f64), run: &Run) -> Result<Value> {
    let mut out = BufWriter::new(File::create(run.benchmark_output.as_ref().unwrap())?);
    let target_ns = run.benchmark_min_ms * 1_000_000.0;
    let calibration_target_ns = target_ns * 1.5;
    // Bound calibration to 12 blocks and at most one million integrations per block.
    let max_repetitions = 1_000_000u64.min(u64::MAX / run.benchmark_steps);
    let mut repetitions = 1;
    let mut calibration_blocks = 0;
    for _ in 0..12 {
        let block = timed_block(initial, advance, run, repetitions);
        calibration_blocks += 1;
        if block.failed
            || block.elapsed_ns as f64 >= calibration_target_ns
            || repetitions == max_repetitions
        {
            break;
        }
        let factor =
            (calibration_target_ns / block.elapsed_ns.max(1) as f64 * 1.1).clamp(2.0, 100.0);
        repetitions = ((repetitions as f64 * factor).ceil() as u64).min(max_repetitions);
    }
    let calibrated_repetitions = repetitions;
    let _warmup = timed_block(initial, advance, run, repetitions);
    writeln!(
        out,
        "sample_index,elapsed_ns,repetitions,steps_per_integration,effective_steps,ns_per_step,status,valid_steps,reached_time_s,failed_at_s,retries"
    )?;
    let mut costs = Vec::new();
    let mut failures = 0;
    let mut short_samples = 0;
    let mut timing_target_not_met_samples = 0;
    let mut total_sample_retries = 0;
    for index in 0..run.benchmark_samples {
        let mut block = timed_block(initial, advance, run, repetitions);
        let mut retries = 0;
        while !block.failed
            && (block.elapsed_ns as f64) < target_ns
            && repetitions < max_repetitions
            && retries < 12
        {
            let factor =
                (calibration_target_ns / block.elapsed_ns.max(1) as f64 * 1.1).clamp(2.0, 100.0);
            repetitions = ((repetitions as f64 * factor).ceil() as u64).min(max_repetitions);
            retries += 1;
            block = timed_block(initial, advance, run, repetitions);
        }
        total_sample_retries += retries;
        let cost = block.elapsed_ns as f64 / block.effective_steps as f64;
        let status = if block.failed {
            "integration_failed"
        } else if (block.elapsed_ns as f64) < target_ns {
            "timing_target_not_met"
        } else {
            "completed"
        };
        let reached = block.reached_steps as f64 * run.step;
        let failed_at = if block.failed {
            format!("{:.17e}", (block.reached_steps + 1) as f64 * run.step)
        } else {
            String::new()
        };
        writeln!(
            out,
            "{index},{},{},{},{},{cost:.17e},{status},{},{reached:.17e},{failed_at},{retries}",
            block.elapsed_ns,
            block.repetitions,
            run.benchmark_steps,
            block.effective_steps,
            block.valid_steps
        )?;
        if block.failed {
            failures += 1;
        } else if status == "timing_target_not_met" {
            timing_target_not_met_samples += 1;
        } else {
            costs.push(cost);
        }
        if (block.elapsed_ns as f64) < target_ns {
            short_samples += 1;
        }
    }
    out.flush()?;
    costs.sort_by(f64::total_cmp);
    let quantile = |p: f64| -> Option<f64> {
        if costs.is_empty() {
            return None;
        }
        let position = p * (costs.len() - 1) as f64;
        let lo = position.floor() as usize;
        let hi = position.ceil() as usize;
        Some(costs[lo] + (costs[hi] - costs[lo]) * position.fract())
    };
    Ok(json!({
        "status": if failures > 0 { "integration_failed" } else if timing_target_not_met_samples > 0 { "timing_target_not_met" } else { "completed" },
        "samples": run.benchmark_samples,
        "completed_samples": costs.len(),
        "failed_samples": failures,
        "samples_below_min_ms": short_samples,
        "timing_target_not_met_samples": timing_target_not_met_samples,
        "total_sample_retries": total_sample_retries,
        "max_retries_per_sample": 12,
        "calibration_blocks": calibration_blocks,
        "calibration_target_ms": run.benchmark_min_ms * 1.5,
        "warmup_blocks": 1,
        "max_repetitions": max_repetitions,
        "calibrated_repetitions": calibrated_repetitions,
        "final_repetitions": repetitions,
        "steps_per_integration": run.benchmark_steps,
        "min_ms": run.benchmark_min_ms,
        "median_ns_per_step": quantile(0.5),
        "q1_ns_per_step": quantile(0.25),
        "q3_ns_per_step": quantile(0.75),
        "iqr_ns_per_step": quantile(0.75).zip(quantile(0.25)).map(|(q3, q1)| q3 - q1),
        "statistics_scope": "completed samples meeting min_ms only; discarded short attempts, calibration, and warmup excluded; linear-interpolated quantiles",
        "release_build": !cfg!(debug_assertions),
    }))
}

fn write_summary(path: &str, summary: &Value) -> Result<()> {
    let mut out = BufWriter::new(File::create(path)?);
    serde_json::to_writer_pretty(&mut out, summary)?;
    writeln!(out)?;
    out.flush()?;
    Ok(())
}

fn execute<M: Model>(initial: M, advance: fn(&mut M, f64), run: Run) -> Result<()> {
    let initial_energy = initial.energy(run.mass);
    if !initial_energy.is_finite() || !run.energy_scale.is_finite() || run.energy_scale <= 0.0 {
        return Err("parameters produce nonfinite initial energy or invalid energy scale".into());
    }
    let mut out = BufWriter::new(File::create(&run.output)?);
    writeln!(
        out,
        "time_s,theta1_rad,omega1_rad_s,theta2_rad,omega2_rad_s,energy_j"
    )?;
    row(&mut out, 0.0, initial, initial_energy)?;
    let mut state = initial;
    let mut energy = initial_energy;
    let mut valid_steps = 0;
    let mut last_export = 0;
    let mut max_error = 0.0f64;
    let mut max_normalized_error = 0.0f64;
    let energy_denominator = initial_energy.abs().max(run.energy_scale);
    let mut failure_reason = None;
    let mut failed_at = None;
    for index in 1..=run.steps {
        let mut next = state;
        advance(&mut next, run.step);
        let next_energy = next.energy(run.mass);
        let error = (next_energy - initial_energy).abs();
        let normalized_error = error / energy_denominator;
        let reason = if !next.finite() {
            Some("nonfinite state")
        } else if !next_energy.is_finite() {
            Some("nonfinite energy")
        } else if !error.is_finite() || !normalized_error.is_finite() {
            Some("nonfinite energy drift")
        } else {
            None
        };
        if let Some(reason) = reason {
            failure_reason = Some(reason);
            failed_at = Some(index as f64 * run.step);
            break;
        }
        state = next;
        energy = next_energy;
        valid_steps = index;
        max_error = max_error.max(error);
        max_normalized_error = max_normalized_error.max(normalized_error);
        if index % run.sample_steps == 0 {
            row(&mut out, index as f64 * run.step, state, energy)?;
            last_export = index;
        }
    }
    if last_export != valid_steps {
        row(&mut out, valid_steps as f64 * run.step, state, energy)?;
    }
    out.flush()?;
    let mut summary = json!({
        "status": if failure_reason.is_some() { "integration_failed" } else { "completed" },
        "failure_reason": failure_reason,
        "requested_duration_s": run.duration,
        "reached_time_s": valid_steps as f64 * run.step,
        "valid_steps": valid_steps,
        "failed_at_s": failed_at,
        "initial_energy_j": initial_energy,
        "energy_scale_j": run.energy_scale,
        "max_energy_error_j": max_error,
        "max_energy_error_normalized": max_normalized_error,
        "benchmark_scope": BENCHMARK_SCOPE,
        "benchmark_duration_s": run.benchmark_duration,
        "benchmark_status": if run.benchmark_output.is_some() { "pending" } else { "not_requested" },
        "benchmark_failure_reason": null,
        "benchmark": null,
    });
    write_summary(&run.summary, &summary)?;
    if run.benchmark_output.is_some() {
        match benchmark(initial, advance, &run) {
            Ok(result) => {
                summary["benchmark_status"] = result["status"].clone();
                summary["benchmark"] = result;
            }
            Err(error) => {
                summary["benchmark_status"] = json!("failed");
                summary["benchmark_failure_reason"] = json!(error.to_string());
                write_summary(&run.summary, &summary)?;
                return Err(error);
            }
        }
        write_summary(&run.summary, &summary)?;
    }
    Ok(())
}

fn main() {
    if let Err(error) = cli() {
        eprintln!("experiments: {error}");
        std::process::exit(1);
    }
}

fn cli() -> Result<()> {
    let mut args = BTreeMap::new();
    let mut input = env::args().skip(1);
    while let Some(key) = input.next() {
        if !key.starts_with("--") {
            return Err(format!("expected a named --option, got {key}").into());
        }
        let value = input
            .next()
            .ok_or_else(|| format!("missing value for {key}"))?;
        if value.starts_with("--") || args.insert(key.clone(), value).is_some() {
            return Err(format!("missing value or duplicate option: {key}").into());
        }
    }
    let model = required(&mut args, "--model")?;
    let method = required(&mut args, "--method")?;
    let step = number(&mut args, "--step", None)?;
    let duration = number(&mut args, "--duration", None)?;
    let sample_interval = number(&mut args, "--sample-interval", None)?;
    let gravity = number(&mut args, "--gravity", Some(GRAVITY))?;
    let mass1 = number(&mut args, "--mass1", Some(1.0))?;
    let mass2 = number(&mut args, "--mass2", Some(1.0))?;
    let length1 = number(&mut args, "--length1", Some(1.0))?;
    let length2 = number(&mut args, "--length2", Some(1.0))?;
    let angle1 = number(&mut args, "--angle1", Some(0.0))?;
    let angle2 = number(&mut args, "--angle2", Some(0.0))?;
    let omega1 = number(&mut args, "--omega1", Some(0.0))?;
    let omega2 = number(&mut args, "--omega2", Some(0.0))?;
    let damping = number(&mut args, "--damping", Some(0.0))?;
    if step <= 0.0 || [mass1, mass2, length1, length2].iter().any(|x| *x <= 0.0) {
        return Err("step, masses, and lengths must be positive".into());
    }
    if gravity != GRAVITY {
        return Err("the shared engine supports only --gravity 9.81".into());
    }
    if damping < 0.0 || (damping != 0.0 && (method == "verlet" || model == "double")) {
        return Err(
            "damping must be nonnegative; Verlet and the double model require zero damping".into(),
        );
    }
    let output = required(&mut args, "--output")?;
    let summary = required(&mut args, "--summary")?;
    let benchmark_output = args.remove("--benchmark-output");
    let benchmark_duration = number(&mut args, "--benchmark-duration", Some(2.0))?;
    let benchmark_samples = number(&mut args, "--benchmark-samples", Some(9.0))?;
    let benchmark_min_ms = number(&mut args, "--benchmark-min-ms", Some(20.0))?;
    if benchmark_samples.fract() != 0.0 || !(1.0..=10_000.0).contains(&benchmark_samples) {
        return Err("--benchmark-samples must be an integer in 1..=10000".into());
    }
    if !(20.0..=5000.0).contains(&benchmark_min_ms) {
        return Err("--benchmark-min-ms must be in 20..=5000".into());
    }
    if !args.is_empty() {
        return Err(format!("unknown options: {:?}", args.keys().collect::<Vec<_>>()).into());
    }
    if output == summary
        || benchmark_output
            .as_ref()
            .is_some_and(|p| p == &output || p == &summary || p.is_empty())
    {
        return Err("output, summary, and benchmark paths must be nonempty and distinct".into());
    }
    let run = Run {
        step,
        duration,
        steps: step_count(duration, step, "--duration", true)?,
        sample_steps: step_count(sample_interval, step, "--sample-interval", false)?,
        mass: mass1,
        energy_scale: if model == "single" {
            mass1 * GRAVITY * length1
        } else {
            (mass1 + mass2) * GRAVITY * length1 + mass2 * GRAVITY * length2
        },
        output,
        summary,
        benchmark_steps: if benchmark_output.is_some() {
            step_count(benchmark_duration, step, "--benchmark-duration", false)?
        } else {
            if benchmark_duration <= 0.0 {
                return Err("--benchmark-duration must be positive".into());
            }
            1
        },
        benchmark_output,
        benchmark_duration,
        benchmark_samples: benchmark_samples as usize,
        benchmark_min_ms,
    };
    match model.as_str() {
        "single" => {
            let advance = match method.as_str() {
                "euler" => Pendulum::update_euler,
                "euler_cromer" => Pendulum::update_euler_cromer,
                "verlet" => Pendulum::update_verlet,
                "rk4" => Pendulum::update_rk4,
                _ => return Err("method must be euler, euler_cromer, verlet, or rk4".into()),
            };
            execute(
                Pendulum {
                    radius: length1,
                    angle: angle1,
                    angular_velocity: omega1,
                    damping,
                },
                advance,
                run,
            )
        }
        "double" => {
            let advance = match method.as_str() {
                "euler" => DoublePendulum::update_euler,
                "euler_cromer" => DoublePendulum::update_euler_cromer,
                "rk4" => DoublePendulum::update_rk4,
                "verlet" => return Err("Verlet is not available for the double pendulum".into()),
                _ => return Err("method must be euler, euler_cromer, or rk4 for double".into()),
            };
            execute(
                DoublePendulum {
                    mass1,
                    mass2,
                    length1,
                    length2,
                    angle1,
                    angle2,
                    angular_velocity1: omega1,
                    angular_velocity2: omega2,
                },
                advance,
                run,
            )
        }
        _ => Err("--model must be single or double".into()),
    }
}
