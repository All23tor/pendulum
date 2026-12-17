#!/usr/bin/env python3
"""Run the shared Rust engine serially, retaining every case and its failures."""

import argparse
import csv
import datetime
import hashlib
import importlib.metadata
import json
import math
import os
import platform
import shutil
import subprocess
import sys
from pathlib import Path
from zoneinfo import ZoneInfo

ROOT = Path(__file__).resolve().parents[1]
RUN_FIELDS = ["run_id", "model", "method", "scenario", "step_s", "requested_duration_s",
              "reached_time_s", "status", "failure_reason", "trajectory", "summary",
              "benchmark_status", "benchmark_failure_reason", "process_exit_code"]
BENCHMARK_FIELDS = ["run_id", "model", "method", "scenario", "step_s", "sample_index",
                    "elapsed_ns", "repetitions", "steps_per_integration", "effective_steps",
                    "ns_per_step", "status", "valid_steps", "reached_time_s", "failed_at_s", "retries"]


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    temporary.replace(path)


def read_csv(path):
    if not path.exists():
        return []
    with path.open(newline="", encoding="utf-8") as stream:
        return list(csv.DictReader(stream))


def write_csv(path, rows, fields):
    temporary = path.with_suffix(path.suffix + ".tmp")
    with temporary.open("w", newline="", encoding="utf-8") as stream:
        writer = csv.DictWriter(stream, fieldnames=fields)
        writer.writeheader()
        writer.writerows({key: row.get(key, "") for key in fields} for row in rows)
    temporary.replace(path)


def reusable_case(row, output, sample_path, config, skip_benchmarks):
    if not row or row["status"] not in {"completed", "integration_failed"}:
        return False
    try:
        summary = json.loads((output / row["summary"]).read_text())
        trajectory = read_csv(output / row["trajectory"])
        if (summary["status"] != row["status"] or not trajectory
                or float(trajectory[0]["time_s"]) != 0
                or not math.isclose(float(trajectory[-1]["time_s"]), summary["reached_time_s"], abs_tol=1e-12)
                or not math.isclose(float(row["reached_time_s"]), summary["reached_time_s"], abs_tol=1e-12)):
            return False
        if not skip_benchmarks:
            samples = read_csv(sample_path)
            if (len(samples) != config["benchmark"]["samples"]
                    or len({s["sample_index"] for s in samples}) != len(samples)):
                return False
            for sample in samples:
                if sample["status"] not in {"completed", "integration_failed", "timing_target_not_met"}:
                    return False
                if int(sample["effective_steps"]) <= 0 or not math.isfinite(float(sample["ns_per_step"])):
                    return False
                if sample["status"] == "completed" and float(sample["elapsed_ns"]) < config["benchmark"]["min_sample_ms"] * 1e6:
                    return False
        return True
    except (OSError, ValueError, KeyError, TypeError):
        return False


def capture(command):
    result = subprocess.run(command, cwd=ROOT, text=True, capture_output=True, check=False)
    return result.stdout.strip() if result.returncode == 0 else result.stderr.strip()


def manifest(config_path):
    cpu, memory = "unavailable", "unavailable"
    if Path("/proc/cpuinfo").exists():
        cpu = next((line.split(":", 1)[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
                    if line.startswith("model name")), cpu)
    if Path("/proc/meminfo").exists():
        memory = next((line.split(":", 1)[1].strip() for line in Path("/proc/meminfo").read_text().splitlines()
                       if line.startswith("MemTotal:")), memory)
    return {
        "code_commit": capture(["git", "rev-parse", "HEAD"]),
        "started_at": datetime.datetime.now(ZoneInfo("America/Lima")).isoformat(),
        "timezone": "America/Lima",
        "system": platform.platform(), "machine": platform.machine(), "cpu": cpu,
        "logical_cpus": os.cpu_count(), "memory_total": memory,
        "rustc": capture(["rustc", "--version", "--verbose"]), "cargo": capture(["cargo", "--version"]),
        "python": sys.version, "python_executable": sys.executable,
        "python_packages": {name: importlib.metadata.version(name) for name in ("numpy", "scipy", "matplotlib")},
        "build_command": ["cargo", "build", "--release", "--locked", "--no-default-features", "--bin", "experiments"],
        "profile": "release", "features": "no-default-features", "rustflags": os.environ.get("RUSTFLAGS", ""),
        "config_sha256": hashlib.sha256(config_path.read_bytes()).hexdigest(),
        "tracked_worktree_diff": capture(["git", "diff", "HEAD", "--stat"]),
        "benchmark_execution": "Serial on the same host. System load, CPU scaling and OS scheduling are uncontrolled.",
        "benchmark_scope": "Rust Instant: resets, black_box states, preselected integrator, loop bookkeeping and finite-state checks; excludes energy, I/O, Python, calibration and warmup.",
        "gui_parameters": {"single_length_m": 15.0, "single_initial_angle_rad": 0.0,
                           "double_mass1_kg": 1.0, "double_mass2_kg": 0.65,
                           "double_length1_m": 1.0, "double_length2_m": 0.3,
                           "double_angle1_rad": "1.0 + index*0.01, index=0..4", "double_angle2_rad": 1.7,
                           "note": "GUI parameters differ from the tabulated experiments; no GUI capture is experiment data."},
    }


def run_command(command, log):
    heading = "COMMAND: " + " ".join(str(x) for x in command) + "\n"
    log.write_text(heading + "STATUS: running\n", encoding="utf-8")
    result = subprocess.run(command, cwd=ROOT, text=True, capture_output=True, check=False)
    log.write_text(heading + "\nSTDOUT:\n" + result.stdout + "\nSTDERR:\n" + result.stderr
                   + f"\nEXIT: {result.returncode}\n", encoding="utf-8")
    return result.returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--config", type=Path, default=ROOT / "configs/experiments.json")
    parser.add_argument("--output", type=Path, default=ROOT / "results/entrega")
    parser.add_argument("--all", action="store_true", help="also run independent analysis and Lyapunov")
    parser.add_argument("--resume", action="store_true", help="reuse recorded trajectories and benchmark samples")
    parser.add_argument("--skip-build", action="store_true")
    parser.add_argument("--skip-benchmarks", action="store_true")
    args = parser.parse_args()
    config_path, output = args.config.resolve(), args.output.resolve()
    config = json.loads(config_path.read_text(encoding="utf-8"))
    source_status = capture(["git", "status", "--porcelain", "--", "Cargo.toml", "Cargo.lock", "src", "scripts", "configs"])
    if source_status:
        parser.error("commit source/configuration changes before running, so code_commit identifies the measured implementation")
    if config["benchmark"]["warmup_blocks"] != 1:
        parser.error("the Rust benchmark uses exactly one warmup block")
    for directory in ("logs", "trajectories", "summaries", "benchmark_samples"):
        (output / directory).mkdir(parents=True, exist_ok=True)
    saved_config = output / "config.json"
    if args.resume and saved_config.exists() and saved_config.read_bytes() != config_path.read_bytes():
        parser.error("--resume requires the same configuration as the saved run")
    if saved_config != config_path:
        shutil.copyfile(config_path, saved_config)
    manifest_path = output / "manifest.json"
    if not args.resume or not manifest_path.exists():
        write_json(manifest_path, manifest(config_path))
    else:
        recorded = json.loads(manifest_path.read_text())
        changed = capture(["git", "diff", recorded["code_commit"], "HEAD", "--", "Cargo.toml", "Cargo.lock", "src", "scripts", "configs"])
        if changed:
            parser.error("source changed since the saved code_commit; use a new output directory")
    if not args.skip_build:
        print("Building release headless engine", flush=True)
        command = ["cargo", "build", "--release", "--locked", "--no-default-features", "--bin", "experiments"]
        if run_command(command, output / "logs/build.log"):
            print("Build failed; see logs/build.log. Existing results retained.", file=sys.stderr)
            return 1
    metadata = json.loads(capture(["cargo", "metadata", "--format-version", "1", "--no-deps"]))
    binary = Path(metadata["target_directory"]) / "release" / ("experiments.exe" if os.name == "nt" else "experiments")
    if not binary.exists():
        parser.error("release experiments binary missing; run without --skip-build")
    previous = {row["run_id"]: row for row in read_csv(output / "runs.csv")} if args.resume else {}
    progress = dict(previous)
    sample_groups = {}
    if args.resume:
        for sample in read_csv(output / "benchmarks.csv"):
            sample_groups.setdefault(sample["run_id"], []).append(sample)
    processed = 0
    total = sum(len(config["methods"][s["model"]]) * len(config["steps"][s["model"]]) for s in config["scenarios"])
    for scenario in config["scenarios"]:
        model = scenario["model"]
        for method in config["methods"][model]:
            for step in config["steps"][model]:
                run_id = f"{scenario['id']}_{method}_h{step:.10g}".replace(".", "p")
                trajectory = Path("trajectories") / (run_id + ".csv")
                summary_path = Path("summaries") / (run_id + ".json")
                sample_path = output / "benchmark_samples" / (run_id + ".csv")
                identity = dict(run_id=run_id, model=model, method=method, scenario=scenario["id"], step_s=step)
                row = dict(identity, requested_duration_s=config["duration_s"], reached_time_s=0.0,
                           status="runner_failed", failure_reason="", trajectory=str(trajectory), summary=str(summary_path),
                           benchmark_status="not_requested" if args.skip_benchmarks else "pending",
                           benchmark_failure_reason="", process_exit_code="")
                old = previous.get(run_id)
                reusable = reusable_case(old, output, sample_path, config, args.skip_benchmarks)
                processed += 1
                print(f"[{processed}/{total}] {run_id}" + (" (reuse)" if reusable else ""), flush=True)
                if reusable:
                    row = old
                else:
                    p = config[model]
                    options = {"model": model, "method": method, "step": step, "duration": config["duration_s"],
                               "sample-interval": config["sample_interval_s"], "gravity": config["gravity"],
                               "angle1": scenario["angles"][0], "omega1": scenario["velocities"][0],
                               "mass1": p["mass"] if model == "single" else p["mass1"],
                               "length1": p["length"] if model == "single" else p["length1"],
                               "output": output / trajectory, "summary": output / summary_path}
                    if model == "double":
                        options.update(mass2=p["mass2"], length2=p["length2"], angle2=scenario["angles"][1], omega2=scenario["velocities"][1])
                    else:
                        options["damping"] = p["damping"]
                    if not args.skip_benchmarks:
                        options.update({"benchmark-output": sample_path,
                                        "benchmark-duration": config["benchmark"]["duration_s"],
                                        "benchmark-samples": config["benchmark"]["samples"],
                                        "benchmark-min-ms": config["benchmark"]["min_sample_ms"]})
                    command = [str(binary)] + [part for key, value in options.items() for part in ("--" + key, str(value))]
                    try:
                        returncode = run_command(command, output / "logs" / (run_id + ".log"))
                        row["process_exit_code"] = returncode
                        if returncode:
                            row["failure_reason"] = f"process exit {returncode}; see logs/{run_id}.log"
                        if (output / summary_path).exists():
                            summary = json.loads((output / summary_path).read_text())
                            row.update({key: summary[key] for key in ("status", "reached_time_s")})
                            row["failure_reason"] = summary.get("failure_reason") or ""
                            row["benchmark_status"] = summary.get("benchmark_status", "not_requested")
                            row["benchmark_failure_reason"] = summary.get("benchmark_failure_reason") or ""
                    except Exception as error:
                        row["failure_reason"] = str(error)
                progress[run_id] = row
                if sample_path.exists() and row["status"] != "runner_failed":
                    try:
                        sample_groups[run_id] = [dict(identity, **sample) for sample in read_csv(sample_path)]
                    except (OSError, ValueError, KeyError) as error:
                        row["benchmark_status"] = "failed"
                        row["benchmark_failure_reason"] = str(error)
                # Persist after every case; later failures never erase prior evidence.
                write_csv(output / "runs.csv", list(progress.values()), RUN_FIELDS)
                write_csv(output / "benchmarks.csv", [s for group in sample_groups.values() for s in group], BENCHMARK_FIELDS)
    runs = list(progress.values())
    samples = [s for group in sample_groups.values() for s in group]
    stages = {}
    if args.all:
        for name, command in [
            ("analysis", [sys.executable, str(ROOT / "scripts/analyze.py"), "--input", str(output)]),
            ("lyapunov", [sys.executable, str(ROOT / "scripts/lyapunov.py"), "--config", str(saved_config), "--output", str(output)]),
        ]:
            print("Running " + name, flush=True)
            try:
                stages[name] = run_command(command, output / "logs" / (name + ".log"))
                print(f"{name}: exit {stages[name]}; log: {output / 'logs' / (name + '.log')}", flush=True)
            except Exception as error:
                stages[name] = str(error)
    counts = {status: sum(row["status"] == status for row in runs) for status in sorted({row["status"] for row in runs})}
    write_json(output / "logs/execution_summary.json", {
        "finished_at": datetime.datetime.now(ZoneInfo("America/Lima")).isoformat(),
        "expected_cases": total, "recorded_cases": len(runs), "status_counts": counts,
        "benchmark_sample_rows": len(samples), "stage_exit_codes": stages,
        "invocation": [sys.executable] + sys.argv,
        "resume": args.resume, "benchmarks_skipped": args.skip_benchmarks,
    })
    print(f"Finished: {len(runs)}/{total} cases, {counts}; {len(samples)} benchmark samples", flush=True)
    index_status = run_command([sys.executable, str(ROOT / "scripts/summarize.py"), "--input", str(output)],
                               output / "logs/summarize.log")
    print(f"Results index: {output / 'README.md'} (exit {index_status})", flush=True)
    return int(index_status != 0 or any(value != 0 for value in stages.values()) or any(
        row["status"] == "runner_failed" or row.get("benchmark_status") == "failed" for row in runs))


if __name__ == "__main__":
    raise SystemExit(main())
