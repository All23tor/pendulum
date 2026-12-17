#!/usr/bin/env python3
"""Independent references and analysis of the block B CSV contract (blocks C/D).

Run: python scripts/analyze.py --input results/entrega [--config config.json]
Only sampled curves use exported energy; energy maxima always come from the
full-physical-step summary. No interpolation of Rust trajectories is performed.
"""

import argparse
import csv
import json
import math
import traceback
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.lines import Line2D
from matplotlib.ticker import FuncFormatter, LogLocator, NullFormatter
import numpy as np
from scipy.integrate import solve_ivp
from scipy.special import ellipj, ellipk


SUCCESS = {"ok", "success", "completed", "complete"}
STATE_COLUMNS = ["theta1_rad", "omega1_rad_s", "theta2_rad", "omega2_rad_s"]


def write_csv(path, rows, fields=None):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    if fields is None:
        fields = list(dict.fromkeys(key for row in rows for key in row))
    with path.open("w", newline="", encoding="utf-8") as stream:
        writer = csv.DictWriter(stream, fieldnames=fields)
        writer.writeheader()
        writer.writerows({key: row.get(key) for key in fields} for row in rows)


def read_csv(path):
    with Path(path).open(newline="", encoding="utf-8") as stream:
        return list(csv.DictReader(stream))


def write_json(path, value):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8") as stream:
        json.dump(value, stream, indent=2, allow_nan=False)
        stream.write("\n")


def write_table(root, name, rows, fields=None):
    write_csv(root / "tables" / (name + ".csv"), rows, fields)
    columns = fields or list(dict.fromkeys(k for row in rows for k in row))
    with (root / "tables" / (name + ".md")).open("w", encoding="utf-8") as stream:
        stream.write("| " + " | ".join(columns) + " |\n")
        stream.write("| " + " | ".join("---" for _ in columns) + " |\n")
        for row in rows:
            cells = []
            for key in columns:
                value = row.get(key)
                text = "" if value is None else (f"{value:.8g}" if isinstance(value, float) else str(value))
                cells.append(text.replace("|", "/").replace("\n", " "))
            stream.write("| " + " | ".join(cells) + " |\n")


def wrapped(delta):
    return np.arctan2(np.sin(delta), np.cos(delta))


def normalized_delta(a, b, omega_scale):
    delta = np.array(np.asarray(a) - np.asarray(b), dtype=float, copy=True)
    delta[..., 0::2] = wrapped(delta[..., 0::2])
    delta[..., 1::2] /= omega_scale
    return delta


def double_rhs(config):
    """Lagrange equations solved as a 2x2 angular-acceleration mass system.

    Angles are absolute, measured from downward vertical. The off-diagonal
    mass is m2*l1*l2*cos(theta1-theta2); centrifugal terms have opposite signs.
    This derivation does not use the engine's explicit acceleration formulas.
    """
    p = config["double"]
    m1, m2, l1, l2 = (float(p[k]) for k in ("mass1", "mass2", "length1", "length2"))
    g = float(config["gravity"])

    def rhs(_time, state):
        t1, w1, t2, w2 = state
        coupling = m2 * l1 * l2
        cross = coupling * math.cos(t1 - t2)
        mass = np.array([[(m1 + m2) * l1**2, cross], [cross, m2 * l2**2]])
        force = np.array([
            -(m1 + m2) * g * l1 * math.sin(t1) - coupling * math.sin(t1 - t2) * w2**2,
            -m2 * g * l2 * math.sin(t2) + coupling * math.sin(t1 - t2) * w1**2,
        ])
        a1, a2 = np.linalg.solve(mass, force)
        return np.array([w1, a1, w2, a2])

    return rhs


def initial_state(scenario):
    return np.array([v for pair in zip(scenario["angles"], scenario["velocities"]) for v in pair], dtype=float)


def energy(config, model, states):
    g = config["gravity"]
    if model == "single":
        p = config[model]
        return 0.5 * p["mass"] * p["length"]**2 * states[:, 1]**2 + p["mass"] * g * p["length"] * (1 - np.cos(states[:, 0]))
    p = config[model]
    m1, m2, l1, l2 = (p[k] for k in ("mass1", "mass2", "length1", "length2"))
    t1, w1, t2, w2 = states.T
    # Match the engine: both bobs' potential is zero at pivot height.
    return (0.5 * (m1 + m2) * l1**2 * w1**2 + 0.5 * m2 * l2**2 * w2**2
            + m2 * l1 * l2 * w1 * w2 * np.cos(t1 - t2)
            - (m1 + m2) * g * l1 * np.cos(t1) - m2 * g * l2 * np.cos(t2))


def save_reference(path, times, states, energies):
    rows = []
    for t, y, e in zip(times, states, energies):
        values = list(y) if len(y) == 4 else [y[0], y[1], None, None]
        rows.append(dict(zip(["time_s"] + STATE_COLUMNS + ["energy_j"], [t] + values + [e])))
    write_csv(path, rows)


def make_reference(config, scenario, root):
    dt, duration = config["sample_interval_s"], config["duration_s"]
    count = int(round(duration / dt))
    if not np.isclose(count * dt, duration, rtol=0, atol=1e-10):
        raise ValueError("duration_s must be a multiple of sample_interval_s")
    times = np.arange(count + 1, dtype=float) * dt
    model, sid = scenario["model"], scenario["id"]
    state0 = initial_state(scenario)
    options = config["reference"]
    omega_scale = math.sqrt(config["gravity"] / config[model]["length" if model == "single" else "length1"])
    if model == "single":
        if state0[1] != 0 or abs(state0[0]) >= math.pi or config["single"].get("damping", 0) != 0:
            raise ValueError("elliptic reference requires zero velocity/damping and |theta0| < pi")
        k = math.sin(state0[0] / 2)
        sn, cn, _dn, _phase = ellipj(ellipk(k * k) - omega_scale * times, k * k)
        principal = np.column_stack((2 * np.arcsin(k * sn), -2 * k * omega_scale * cn))
        refined = principal.copy()
        kind = "analitica_ellipj"
    else:
        rhs = double_rhs(config)
        solutions = []
        for rtol, atol in [(options["rtol"], options["atol"]), (options["refined_rtol"], options["refined_atol"])]:
            solution = solve_ivp(rhs, (0, duration), state0, method="DOP853", t_eval=times, rtol=rtol, atol=atol)
            if not solution.success or solution.y.shape[1] != len(times) or not np.all(np.isfinite(solution.y)):
                raise RuntimeError("DOP853 reference incomplete: " + solution.message)
            solutions.append(solution.y.T)
        principal, refined = solutions
        kind = "DOP853_principal_refinada"
    distance = np.linalg.norm(normalized_delta(principal, refined, omega_scale), axis=1)
    invalid = np.flatnonzero(distance >= options["valid_distance"])
    last = int(invalid[0]) - 1 if len(invalid) else len(times) - 1
    valid_until = float(times[last]) if last >= 0 else None
    angles = wrapped(principal[:, 0::2] - refined[:, 0::2])
    directory = root / "references"
    save_reference(directory / f"{sid}_principal.csv", times, principal, energy(config, model, principal))
    if model == "double":
        save_reference(directory / f"{sid}_refined.csv", times, refined, energy(config, model, refined))
    write_csv(directory / f"{sid}_discrepancy.csv", [
        {"time_s": t, "normalized_state_distance": d, "angular_rms_rad": float(np.sqrt(np.mean(a*a))),
         "angular_max_rad": float(np.max(np.abs(a))), "in_valid_prefix": i <= last}
        for i, (t, d, a) in enumerate(zip(times, distance, angles))])
    metadata = {"scenario": sid, "kind": kind, "reference_valid_until_s": valid_until,
                "omega_scale_rad_s": omega_scale, "valid_distance": options["valid_distance"],
                "rtol": options["rtol"] if model == "double" else None,
                "atol": options["atol"] if model == "double" else None,
                "refined_rtol": options["refined_rtol"] if model == "double" else None,
                "refined_atol": options["refined_atol"] if model == "double" else None,
                "period_s": float(4 * ellipk(math.sin(state0[0] / 2)**2) / omega_scale) if model == "single" else None,
                "energy_zero": "downward equilibrium" if model == "single" else "pivot height",
                "prefix_is_operational_not_accuracy_guarantee": True}
    write_json(directory / f"{sid}_metadata.json", metadata)
    return {"times": times, "principal": principal, "refined": refined,
            "valid_until": valid_until, "omega_scale": omega_scale, "kind": kind}


def load_trajectory(path, model):
    rows = read_csv(path)
    if not rows:
        raise ValueError("empty trajectory")
    columns = STATE_COLUMNS[:2] if model == "single" else STATE_COLUMNS
    times = np.array([float(r["time_s"]) for r in rows])
    states = np.array([[float(r[k]) for k in columns] for r in rows])
    energies = np.array([float(r["energy_j"]) for r in rows])
    if not np.all(np.isfinite(times)) or not np.all(np.isfinite(states)) or not np.all(np.isfinite(energies)):
        raise ValueError("trajectory contains non-finite data; expected valid prefix only")
    if abs(times[0]) > 1e-10 or np.any(np.diff(times) <= 0):
        raise ValueError("trajectory must start at zero with strictly increasing times")
    return times, states, energies


def horizon_result(run, times, distance, reference, config):
    result = {k: run[k] for k in ("run_id", "model", "method", "scenario", "step_s")}
    limit = reference["valid_until"]
    result.update(horizon_s=None, confirmation_time_s=None, observed_until_s=None,
                  reference_valid_until_s=limit, threshold=config["horizon"]["threshold"],
                  sustain_s=config["horizon"]["sustain_s"], status=None)
    mask = times <= (limit if limit is not None else -1) + 1e-10
    t, d = times[mask], distance[mask]
    if len(t):
        result["observed_until_s"] = float(t[-1])
    start = None
    for time, value in zip(t, d):
        if value > config["horizon"]["threshold"]:
            if start is None:
                start = float(time)
            if time - start >= config["horizon"]["sustain_s"] - 1e-10:
                result.update(horizon_s=start, confirmation_time_s=float(time), status="observado")
                return result
        else:
            start = None
    if run["status"].lower() not in SUCCESS:
        result["status"] = "ejecucion_fallida"
    elif limit is None or limit < min(float(run["requested_duration_s"]), float(times[-1])) - 1e-10:
        result["status"] = "referencia_no_confiable"
    else:
        result["status"] = "no_observado_en_intervalo"
    return result


def analyze_run(root, config, run, reference):
    metric = {k: run[k] for k in ("run_id", "model", "method", "scenario", "step_s")}
    metric.update(run_status=run["status"], failure_reason=run.get("failure_reason", ""),
                  requested_duration_s=float(run["requested_duration_s"]),
                  reached_time_s=float(run["reached_time_s"]), analysis_status="ok",
                  error_window_s=config["error_window_s"], metric_duration_s=None,
                  angular_rmse_rad=None, angular_max_rad=None, reference_angular_rmse_rad=None,
                  reference_angular_max_rad=None, rmse_status="no_disponible", max_status="no_disponible",
                  initial_energy_j=None, energy_scale_j=None, energy_denominator_j=None,
                  max_energy_error_j=None, max_energy_error_normalized=None,
                  valid_steps=None, failed_at_s=None, energy_status="no_disponible",
                  sampled_max_energy_error_j=None, sampled_max_energy_error_normalized=None,
                  sampled_until_s=None, comparison_start_s=None, comparison_until_s=None,
                  comparison_samples=0, verified_comparison_until_s=None,
                  excluded_final_time_s=None, comparison_note="",
                  reference_valid_until_s=reference["valid_until"] if reference else None)
    issues = []
    try:
        with (root / run["summary"]).open(encoding="utf-8") as stream:
            summary = json.load(stream)
        for key in ("initial_energy_j", "energy_scale_j", "max_energy_error_j", "max_energy_error_normalized", "valid_steps", "failed_at_s"):
            metric[key] = summary[key]
        for key in ("initial_energy_j", "energy_scale_j", "max_energy_error_j", "max_energy_error_normalized"):
            if not math.isfinite(float(metric[key])):
                raise ValueError("non-finite summary " + key)
        denominator = max(abs(metric["initial_energy_j"]), metric["energy_scale_j"])
        if denominator <= 0:
            raise ValueError("non-positive energy denominator")
        metric["energy_denominator_j"] = denominator
        metric["energy_status"] = "ok" if run["status"].lower() in SUCCESS else "prefijo_ejecucion_fallida"
    except Exception as exc:
        metric["energy_status"] = "resumen_invalido"
        issues.append("summary: " + str(exc))
    plot_data, horizon = None, None
    try:
        times, states, energies = load_trajectory(root / run["trajectory"], run["model"])
        metric["sampled_until_s"] = float(times[-1])
        if metric["energy_denominator_j"] is not None:
            de = np.abs(energies - metric["initial_energy_j"])
            metric["sampled_max_energy_error_j"] = float(np.max(de))
            metric["sampled_max_energy_error_normalized"] = float(np.max(de) / metric["energy_denominator_j"])
        plot_data = {"run": run, "times": times, "states": states, "energies": energies, "metric": metric}
        if reference is None:
            raise ValueError("scenario reference unavailable")
        indices = np.rint(times / config["sample_interval_s"]).astype(int)
        on_grid = np.isclose(times, indices * config["sample_interval_s"], rtol=0, atol=1e-9)
        if not np.all(on_grid[:-1]):
            raise ValueError("only the final valid endpoint may be off the sampling grid")
        drop_final = not on_grid[-1]
        if drop_final and (len(times) < 2
                           or times[-1] >= times[-2] + config["sample_interval_s"]
                           or times[-1] > reference["times"][-1] + 1e-9):
            raise ValueError("final off-grid endpoint must precede the next scheduled reference sample")
        comparison_times = times[:-1] if drop_final else times
        indices = indices[:len(comparison_times)]
        if (len(indices) == 0 or indices[0] != 0 or np.any(indices < 0)
                or np.any(indices >= len(reference["times"]))
                or not np.allclose(comparison_times, reference["times"][indices], rtol=0, atol=1e-9)
                or np.any(np.diff(indices) != 1)):
            raise ValueError("trajectory not on complete reference sampling grid")
        metric.update(comparison_start_s=float(comparison_times[0]),
                      comparison_until_s=float(comparison_times[-1]), comparison_samples=len(indices),
                      excluded_final_time_s=float(times[-1]) if drop_final else None,
                      comparison_note="Final off-grid valid endpoint retained in trajectory/energy only; no reference interpolation."
                      if drop_final else "All exported samples lie on the reference grid.")
        verified = comparison_times <= (reference["valid_until"] if reference["valid_until"] is not None else -1) + 1e-10
        if np.any(verified):
            metric["verified_comparison_until_s"] = float(comparison_times[verified][-1])
        principal = reference["principal"][indices]
        comparison_states = states[:len(comparison_times)]
        error = wrapped(comparison_states[:, 0::2] - principal[:, 0::2])
        distance = np.linalg.norm(normalized_delta(comparison_states, principal, reference["omega_scale"]), axis=1)
        plot_data.update(comparison_times=comparison_times, angular_error=error, distance=distance, reference=reference)
        window = config["error_window_s"]
        mask = comparison_times <= window + 1e-10
        metric["metric_duration_s"] = float(comparison_times[mask][-1])
        if (comparison_times[-1] < window - 1e-10 or reference["valid_until"] is None
                or reference["valid_until"] < window - 1e-10
                or not np.isclose(comparison_times[mask][-1], window, atol=1e-9, rtol=0)):
            metric["rmse_status"] = metric["max_status"] = "ventana_incompleta"
        else:
            discrepancy = wrapped(principal[mask, 0::2] - reference["refined"][indices[mask], 0::2])
            for name, observed, ref_error in [
                ("rmse", np.sqrt(np.mean(error[mask]**2)), np.sqrt(np.mean(discrepancy**2))),
                ("max", np.max(np.abs(error[mask])), np.max(np.abs(discrepancy)))]:
                metric[f"angular_{name}_rad"] = float(observed)
                metric[f"reference_angular_{name}_rad"] = float(ref_error)
                metric[f"{name}_status"] = ("ok" if ref_error <= config["reference"]["dominance_ratio"] * observed
                                            else "limitada_por_referencia")
        if run["model"] == "double":
            horizon = horizon_result(run, comparison_times, distance, reference, config)
    except Exception as exc:
        issues.append("trajectory/reference: " + str(exc))
        metric["rmse_status"] = metric["max_status"] = "no_disponible"
    if run["model"] == "double" and horizon is None:
        horizon = {k: run[k] for k in ("run_id", "model", "method", "scenario", "step_s")}
        horizon.update(horizon_s=None, confirmation_time_s=None, observed_until_s=None,
                       reference_valid_until_s=reference["valid_until"] if reference else None,
                       threshold=config["horizon"]["threshold"], sustain_s=config["horizon"]["sustain_s"],
                       status="ejecucion_fallida" if run["status"].lower() not in SUCCESS else "referencia_no_confiable")
    if horizon is not None:
        horizon.update(sampled_until_s=metric["sampled_until_s"], comparison_until_s=metric["comparison_until_s"],
                       excluded_final_time_s=metric["excluded_final_time_s"])
    if issues:
        metric["analysis_status"] = "parcial_o_fallido"
    metric["analysis_reason"] = "; ".join(issues)
    return metric, horizon, plot_data


def convergence_rows(metrics):
    rows = []
    for coarse in metrics:
        for magnitude in ("rmse", "max"):
            fine = next((m for m in metrics if m["scenario"] == coarse["scenario"] and m["method"] == coarse["method"]
                         and np.isclose(float(m["step_s"]) * 2, float(coarse["step_s"]), rtol=1e-10, atol=0)), None)
            row = {k: coarse[k] for k in ("run_id", "model", "scenario", "method", "step_s")}
            row.update(magnitude=magnitude, fine_run_id=fine["run_id"] if fine else None,
                       coarse_run_status=coarse["run_status"], fine_run_status=fine["run_status"] if fine else None,
                       fine_step_s=fine["step_s"] if fine else None, observed_order=None,
                       coarse_error_rad=coarse[f"angular_{magnitude}_rad"],
                       fine_error_rad=fine[f"angular_{magnitude}_rad"] if fine else None,
                       status="sin_paso_mitad")
            if fine:
                statuses = [m[f"{magnitude}_status"] for m in (coarse, fine)]
                if "limitada_por_referencia" in statuses:
                    row["status"] = "limitada_por_referencia"
                elif statuses != ["ok", "ok"]:
                    row["status"] = "metricas_no_validas"
                elif row["coarse_error_rad"] <= 0 or row["fine_error_rad"] <= 0:
                    row["status"] = "error_cero_orden_indefinido"
                else:
                    row.update(observed_order=math.log2(row["coarse_error_rad"] / row["fine_error_rad"]), status="ok")
            rows.append(row)
    return rows


def benchmark_rows(root, runs, config):
    source = root / "benchmarks.csv"
    samples = read_csv(source) if source.exists() else []
    result = []
    for run in runs:
        selected = [s for s in samples if s["run_id"] == run["run_id"]]
        values, reasons, step_counts = [], [], set()
        for sample in selected:
            try:
                if sample["status"].lower() not in SUCCESS:
                    raise ValueError("failed sample")
                elapsed = float(sample["elapsed_ns"])
                effective = int(sample["effective_steps"])
                steps = int(sample["steps_per_integration"])
                repetitions = int(sample["repetitions"])
                if (effective <= 0 or steps <= 0 or repetitions <= 0 or effective != repetitions * steps
                        or not math.isfinite(elapsed) or elapsed <= 0):
                    raise ValueError("invalid elapsed/effective steps")
                if not np.isclose(steps * float(run["step_s"]), config["benchmark"]["duration_s"], rtol=0, atol=1e-9):
                    raise ValueError("step count does not cover configured benchmark duration")
                value = elapsed / effective
                if not np.isclose(value, float(sample["ns_per_step"]), rtol=1e-6, atol=1e-6):
                    raise ValueError("ns_per_step inconsistent with elapsed/effective steps")
                if elapsed < config["benchmark"]["min_sample_ms"] * 1e6:
                    reasons.append("sample_below_min_duration")
                values.append(value)
                step_counts.add(steps)
            except Exception as exc:
                reasons.append(str(exc))
        if len(selected) != config["benchmark"]["samples"]:
            reasons.append("unexpected_sample_count")
        if any(not s.get("sample_index") for s in selected):
            reasons.append("missing_sample_index")
        if len({s.get("sample_index") for s in selected}) != len(selected):
            reasons.append("duplicate_sample_index")
        if len(step_counts) > 1:
            reasons.append("inconsistent_steps_per_integration")
        steps = next(iter(step_counts)) if len(step_counts) == 1 else None
        row = {k: run[k] for k in ("run_id", "model", "scenario", "method", "step_s")}
        row.update(integration_duration_s=config["benchmark"]["duration_s"], sample_count=len(selected),
                   valid_sample_count=len(values), median_ns_per_step=None, q1_ns_per_step=None,
                   q3_ns_per_step=None, iqr_ns_per_step=None,
                   steps_per_integration=steps, median_integration_ns=None,
                   q1_integration_ns=None, q3_integration_ns=None, iqr_integration_ns=None,
                   status="ok" if not reasons and values else "incompleto_o_invalido", reason="; ".join(sorted(set(reasons))))
        if values:
            q1, median, q3 = np.percentile(values, [25, 50, 75])
            row.update(median_ns_per_step=float(median), q1_ns_per_step=float(q1),
                       q3_ns_per_step=float(q3), iqr_ns_per_step=float(q3 - q1))
            if steps is not None:
                row.update(median_integration_ns=float(median * steps), q1_integration_ns=float(q1 * steps),
                           q3_integration_ns=float(q3 * steps), iqr_integration_ns=float((q3 - q1) * steps))
        result.append(row)
    return result


def save_figure(fig, root, name, caption):
    directory = root / "figures"
    directory.mkdir(parents=True, exist_ok=True)
    fig.text(0.01, 0.01, caption, fontsize=8, va="bottom", wrap=True)
    fig.tight_layout(rect=(0, 0.065, 1, 0.97))
    for extension in ("png", "pdf"):
        fig.savefig(directory / f"{name}.{extension}", dpi=160)
    plt.close(fig)


def make_figures(root, config, data, metrics, benchmarks, horizons):
    scenarios = config["scenarios"]
    definitions = [
        ("trajectories", "Angle [rad]", "Representative finest step; solid theta1, dashed theta2; black reference."),
        ("angular_error", "Angular RMS [rad]", "Representative finest step; reference-error curves stop at the verified reference prefix."),
        ("energy_total", "Energy [J]", "Representative finest step; sampled total energy in the engine's potential-zero convention."),
        ("energy_absolute", "Absolute energy deviation [J]", "Representative finest step; sampled energy curves, NOT full-step maxima."),
        ("energy_normalized", "Normalized energy deviation [1]", "Representative finest step; |E-E0|/max(|E0|, E_scale), sampled curves."),
        ("convergence", "Angular RMSE [rad]", f"All steps; reliable complete 0..{config['error_window_s']:g}s prefixes may belong to later-failed {config['duration_s']:g}s runs."),
        ("cost_per_step", "Median cost [ns/step]", "All configured steps; actual Rust benchmark samples, IQR bars; no Python timings."),
        ("cost_vs_accuracy", "Angular RMSE [rad]", f"Valid complete 0..{config['error_window_s']:g}s prefix vs same-run valid {config['benchmark']['duration_s']:g}s benchmark cost (ns/step * steps); h [s]. Later {config['duration_s']:g}s failure allowed."),
    ]
    for name, ylabel, caption in definitions:
        cols = min(3, len(scenarios))
        fig, axes = plt.subplots(math.ceil(len(scenarios) / cols), cols, figsize=(13, 7), squeeze=False)
        for ax, scenario in zip(axes.flat, scenarios):
            sid, model = scenario["id"], scenario["model"]
            finest = min(config["steps"][model])
            ax.set_title(f"{sid} ({model})" + (f", h={finest:g} s" if name in {"trajectories", "angular_error", "energy_total", "energy_absolute", "energy_normalized"} else f", window={config['error_window_s']:g} s" if name in {"convergence", "cost_vs_accuracy"} else f", integration={config['benchmark']['duration_s']:g} s"))
            for method in config["methods"][model]:
                subset = sorted([m for m in metrics if m["scenario"] == sid and m["method"] == method], key=lambda m: float(m["step_s"]))
                if name in {"convergence", "cost_per_step", "cost_vs_accuracy"}:
                    points = []
                    for m in subset:
                        b = next((b for b in benchmarks if b["run_id"] == m["run_id"] and b["status"] == "ok"), None)
                        reliable = m["rmse_status"] == "ok"
                        if name == "convergence" and reliable and m["angular_rmse_rad"] > 0:
                            points.append((float(m["step_s"]), m["angular_rmse_rad"]))
                        elif name == "cost_per_step" and b:
                            x, y = float(m["step_s"]), b["median_ns_per_step"]
                            ax.errorbar(x, y, yerr=[[y-b["q1_ns_per_step"]], [b["q3_ns_per_step"]-y]], fmt=".", color="0.5")
                            points.append((x, y))
                        elif name == "cost_vs_accuracy" and b and reliable and m["angular_rmse_rad"] > 0:
                            points.append((b["median_integration_ns"] / 1000, m["angular_rmse_rad"]))
                            ax.annotate(f"{float(m['step_s']):g}", points[-1], fontsize=6)
                    if points:
                        ax.plot(*np.array(points).T, "o-", markersize=3, label=method)
                else:
                    item = next((d for d in data if d["run"]["scenario"] == sid and d["run"]["method"] == method
                                 and np.isclose(float(d["run"]["step_s"]), finest)), None)
                    if item is None:
                        continue
                    t = item["times"]
                    if name == "trajectories":
                        line, = ax.plot(t, item["states"][:, 0], label=method, linewidth=0.8)
                        if model == "double":
                            ax.plot(t, item["states"][:, 2], "--", color=line.get_color(), linewidth=0.7)
                    elif name == "angular_error" and "angular_error" in item:
                        t = item["comparison_times"]
                        limit = item["reference"]["valid_until"]
                        mask = t <= (limit if limit is not None else -1) + 1e-10
                        ax.plot(t[mask], np.sqrt(np.mean(item["angular_error"][mask]**2, axis=1)), label=method, linewidth=0.8)
                    elif name == "energy_total":
                        ax.plot(t, item["energies"], label=method, linewidth=0.8)
                    elif name.startswith("energy") and item["metric"]["energy_denominator_j"] is not None:
                        value = np.abs(item["energies"] - item["metric"]["initial_energy_j"])
                        if name == "energy_normalized":
                            value /= item["metric"]["energy_denominator_j"]
                        ax.plot(t, value, label=method, linewidth=0.8)
            if name == "trajectories":
                ref = next((d["reference"] for d in data if d["run"]["scenario"] == sid and "reference" in d), None)
                if ref:
                    mask = ref["times"] <= (ref["valid_until"] if ref["valid_until"] is not None else -1)
                    ax.plot(ref["times"][mask], ref["principal"][mask, 0], "k:", linewidth=0.8, label="reference theta1")
                    if model == "double":
                        ax.plot(ref["times"][mask], ref["principal"][mask, 2], "k--", linewidth=0.8, label="reference theta2")
            if name in {"convergence", "cost_vs_accuracy"}:
                ax.set_xscale("log")
                ax.set_yscale("log")
            elif name == "cost_per_step":
                ax.set_xscale("log")
            elif name in {"angular_error", "energy_absolute", "energy_normalized"}:
                ax.set_yscale("symlog", linthresh=1e-14)
            if name in {"convergence", "cost_per_step"}:
                steps = config["steps"][model]
                ax.set_xticks(steps, [f"{step:g}" for step in steps])
                ax.xaxis.set_minor_formatter(NullFormatter())
                ax.tick_params(axis="x", labelsize=8)
            elif name == "cost_vs_accuracy":
                ax.xaxis.set_major_locator(LogLocator(base=10, subs=(1, 2, 5), numticks=6))
                ax.xaxis.set_major_formatter(FuncFormatter(lambda value, _position: f"{value:g}"))
                ax.xaxis.set_minor_formatter(NullFormatter())
                ax.tick_params(axis="x", labelsize=7, labelrotation=30)
            ax.set_xlabel("Step h [s]" if name in {"convergence", "cost_per_step"} else f"{config['benchmark']['duration_s']:g}s integration time [us]" if name == "cost_vs_accuracy" else "Time [s]")
            ax.set_ylabel(ylabel)
            ax.grid(alpha=0.25)
            if ax.get_legend_handles_labels()[0]:
                ax.legend(fontsize=6)
            else:
                ax.text(0.5, 0.5, "No valid data", ha="center", transform=ax.transAxes)
        for ax in list(axes.flat)[len(scenarios):]:
            ax.set_visible(False)
        save_figure(fig, root, name, caption + " Omitted/failed/limited cases remain in CSV tables.")
    doubles = [s for s in scenarios if s["model"] == "double"]
    if doubles:
        fig, axes = plt.subplots(1, len(doubles), figsize=(13, 4), squeeze=False)
        styles = {
            "observado": ("C0", "o", "Observed"),
            "no_observado_en_intervalo": ("0.5", "x", "Not observed"),
            "referencia_no_confiable": ("C1", "^", "Ref. limit"),
            "ejecucion_fallida": ("C3", "v", "Run failed"),
        }
        handles = [Line2D([], [], color=color, marker=marker, linestyle="none",
                          markerfacecolor=color if status == "observado" else "none", label=label)
                   for status, (color, marker, label) in styles.items()]
        for ax, scenario in zip(axes.flat, doubles):
            rows = [r for r in horizons if r["scenario"] == scenario["id"]]
            for i, row in enumerate(rows):
                observed = row["status"] == "observado"
                value = row["horizon_s"] if observed else row["observed_until_s"]
                if value is not None:
                    color, marker, _label = styles[row["status"]]
                    ax.plot(i, value, marker=marker, color=color, linestyle="none",
                            markerfacecolor=color if observed else "none")
            ax.set_xticks(range(len(rows)), [f"{r['method']}\nh={float(r['step_s']):g}" for r in rows], rotation=90, fontsize=6)
            ax.set_title(scenario["id"])
            ax.set_ylabel("Horizon / observed limit [s]")
            ax.set_xlabel("Method and step [s]")
            ax.margins(x=0.05, y=0.25)
            ax.legend(handles=handles, loc="upper right", ncol=2, fontsize=6,
                      handletextpad=0.3, columnspacing=0.8)
            ax.grid(alpha=0.25)
        save_figure(fig, root, "horizons", "Filled circles: confirmed horizon. All other markers: observation limit ONLY, not a horizon; legend distinguishes unobserved, reference-limited and failed runs.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--config", type=Path)
    args = parser.parse_args()
    root = args.input
    with (args.config or root / "config.json").open(encoding="utf-8") as stream:
        config = json.load(stream)
    runs = read_csv(root / "runs.csv")
    # Missing combinations are analysis records, never invented trajectories.
    missing = []
    for scenario in config["scenarios"]:
        for method in config["methods"][scenario["model"]]:
            for step in config["steps"][scenario["model"]]:
                matches = [r for r in runs if r["scenario"] == scenario["id"] and r["method"] == method
                           and r["model"] == scenario["model"] and np.isclose(float(r["step_s"]), step, rtol=1e-10, atol=0)]
                if not matches:
                    run = dict(run_id=f"missing_{scenario['id']}_{method}_{step:g}", model=scenario["model"],
                               method=method, scenario=scenario["id"], step_s=step,
                               requested_duration_s=config["duration_s"], reached_time_s=0,
                               status="missing", failure_reason="missing from runs.csv", trajectory="", summary="")
                    runs.append(run)
                    missing.append(run["run_id"])
    metrics, horizons, data, logs = [], [], [], []
    for scenario in config["scenarios"]:
        print("Analyzing " + scenario["id"], flush=True)
        reference = None
        try:
            reference = make_reference(config, scenario, root)
        except Exception:
            logs.append({"scenario": scenario["id"], "stage": "reference", "error": traceback.format_exc()})
        for run in [r for r in runs if r["scenario"] == scenario["id"]]:
            metric, horizon, plot_data = analyze_run(root, config, run, reference)
            metrics.append(metric)
            if metric["analysis_status"] != "ok":
                logs.append({"run_id": run["run_id"], "stage": "analysis", "error": metric["analysis_reason"]})
            if horizon:
                horizons.append(horizon)
            if plot_data:
                data.append(plot_data)
    for run in runs:
        if run["scenario"] not in {s["id"] for s in config["scenarios"]}:
            metric, horizon, _ = analyze_run(root, config, run, None)
            metrics.append(metric)
            if horizon:
                horizons.append(horizon)
            logs.append({"run_id": run["run_id"], "error": "scenario not in configuration"})
    write_csv(root / "metrics.csv", metrics)
    write_csv(root / "horizons.csv", horizons, list(horizons[0]) if horizons else ["run_id", "horizon_s", "status"])
    identity = ["run_id", "model", "scenario", "method", "step_s", "run_status"]
    write_table(root, "accuracy", metrics, identity + ["error_window_s", "metric_duration_s", "sampled_until_s", "comparison_start_s", "comparison_until_s", "comparison_samples", "verified_comparison_until_s", "excluded_final_time_s", "comparison_note", "angular_rmse_rad", "reference_angular_rmse_rad", "rmse_status", "angular_max_rad", "reference_angular_max_rad", "max_status", "analysis_reason"])
    write_table(root, "convergence", convergence_rows(metrics))
    write_table(root, "energy", metrics, identity + ["reached_time_s", "initial_energy_j", "energy_scale_j", "energy_denominator_j", "max_energy_error_j", "max_energy_error_normalized", "valid_steps", "failed_at_s", "energy_status", "sampled_max_energy_error_j", "sampled_max_energy_error_normalized"])
    benchmarks = []
    try:
        benchmarks = benchmark_rows(root, runs, config)
        write_table(root, "benchmark", benchmarks)
        invalid_benchmarks = sum(b["status"] != "ok" for b in benchmarks)
        if invalid_benchmarks:
            logs.append({"stage": "benchmark", "error": f"{invalid_benchmarks} cases have incomplete/invalid benchmark samples; see tables/benchmark.csv"})
    except Exception:
        logs.append({"stage": "benchmark", "error": traceback.format_exc()})
    try:
        make_figures(root, config, data, metrics, benchmarks, horizons)
    except Exception:
        logs.append({"stage": "figures", "error": traceback.format_exc()})
    write_json(root / "logs" / "analysis_status.json", {
        "status": "parcial" if logs else "ok", "runs_analyzed": len(metrics),
        "missing_runs": missing, "run_status_counts": {s: sum(m["run_status"] == s for m in metrics) for s in sorted({m["run_status"] for m in metrics})},
        "rmse_status_counts": {s: sum(m["rmse_status"] == s for m in metrics) for s in sorted({m["rmse_status"] for m in metrics})},
        "horizon_status_counts": {s: sum(h["status"] == s for h in horizons) for s in sorted({h["status"] for h in horizons})},
        "issues": logs,
        "conventions": ["Angular RMSE averages squared wrapped errors over all arms and all samples of the complete common window, including t=0.",
                        "Elliptic reference discrepancy is zero by construction, not a floating-point error bound.",
                        "DOP853 principal/refined agreement is an operational check, not a proof of accuracy.",
                        "Reference prefix stops permanently at first distance >= valid_distance.",
                        "Sustained horizons use consecutive exported samples strictly above threshold; no sub-sample claim is made.",
                        "A confirmed crossing preceding a later execution failure remains observado; run status remains in metrics/runs.",
                        "Benchmark quartiles use numpy.percentile linear interpolation; incomplete sample sets are not ranked.",
                        "Integration cost is per-step cost times measured steps_per_integration; cost-vs-accuracy converts ns to us.",
                        "Only a final valid off-grid endpoint may be excluded from reference comparisons; raw trajectory/energy curves retain it. Comparison intervals are recorded per run.",
                        "Full-step energy maxima are copied only from summary JSON, never reconstructed from sampled curves."]})
    print(f"Analysis complete: {len(metrics)} rows, {len(logs)} issues; see logs/analysis_status.json", flush=True)


if __name__ == "__main__":
    main()
