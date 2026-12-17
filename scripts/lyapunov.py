#!/usr/bin/env python3
"""Finite-distance Benettin estimates for the double-pendulum scenarios.

Run: python scripts/lyapunov.py --config configs/experiments.json --output ROOT
Operational stabilization (not a theorem): the last two configured checkpoints
must be positive, farther than near_zero_threshold from zero, and differ by no
more than max(absolute tolerance, relative tolerance * max(abs(estimates))).
Every D3 one-at-a-time refinement must pass that same checkpoint test and its
final estimate must agree with baseline under the same tolerance. Otherwise
the scenario is inconcluso. No claim of chaos is made from integrator mismatch.
"""

import argparse
import json
import math
import traceback
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from scipy.integrate import solve_ivp

try:
    from .analyze import double_rhs, initial_state, normalized_delta, save_figure, write_csv, write_json, write_table
except ImportError:
    from analyze import double_rhs, initial_state, normalized_delta, save_figure, write_csv, write_json, write_table


def agrees(a, b, options):
    return abs(a - b) <= max(options["stability_absolute_tolerance"],
                             options["stability_relative_tolerance"] * max(abs(a), abs(b)))


def estimate(config, scenario, params):
    """Integrate each base/perturbed pair together, then replace perturbation.

    Boundaries include transient end and checkpoints exactly; a last shortened
    tau interval is allowed and its actual duration enters the denominator.
    """
    rhs = double_rhs(config)
    omega_scale = math.sqrt(config["gravity"] / config["double"]["length1"])
    base = initial_state(scenario)
    perturbed = base.copy()
    perturbed[0] += params["delta0"]
    delta0, tau = params["delta0"], params["tau_s"]
    transient, accumulation = params["transient_s"], params["accumulation_s"]
    checkpoints = sorted(set(float(t) for t in params["checkpoints_s"]))
    if (not all(math.isfinite(v) for v in [delta0, tau, transient, accumulation, params["rtol"], params["atol"]] + checkpoints)
            or not 0 < delta0 < math.pi or tau <= 0 or transient < 0 or accumulation <= 0
            or params["rtol"] <= 0 or params["atol"] <= 0
            or any(t <= 0 or t > accumulation for t in checkpoints)):
        raise ValueError("invalid Lyapunov parameters/checkpoints")

    def pair_rhs(time, state):
        return np.concatenate((rhs(time, state[:4]), rhs(time, state[4:])))

    rows, estimates = [], {}
    log_sum, total_time = 0.0, 0.0
    error = None
    # Reset the interval grid at the end of the transient and each checkpoint.
    boundaries = sorted(set([transient] + [transient + t for t in checkpoints] + [transient + accumulation]))
    try:
        for boundary in boundaries:
            while total_time < boundary:
                end = min(total_time + tau, boundary)
                if boundary - end <= 8 * np.spacing(boundary):
                    end = boundary
                if end <= total_time:
                    raise RuntimeError("tau does not advance floating-point integration time")
                solution = solve_ivp(pair_rhs, (total_time, end), np.concatenate((base, perturbed)),
                                     method="DOP853", rtol=params["rtol"], atol=params["atol"], t_eval=[end])
                if not solution.success or solution.y.shape != (8, 1) or not np.all(np.isfinite(solution.y)):
                    raise RuntimeError("DOP853 pair failed: " + solution.message)
                base, evolved = solution.y[:4, -1], solution.y[4:, -1]
                delta = normalized_delta(evolved, base, omega_scale)
                distance = float(np.linalg.norm(delta))
                if not math.isfinite(distance) or distance <= 0:
                    raise RuntimeError("perturbation collapsed or became non-finite")
                growth = math.log(distance / delta0)
                accumulating = total_time >= transient
                if accumulating:
                    log_sum += growth
                accumulated_time = max(0.0, end - transient)
                value = log_sum / accumulated_time if accumulating and accumulated_time > 0 else None
                direction = delta / distance
                physical_delta = delta0 * direction
                physical_delta[1::2] *= omega_scale
                perturbed = base + physical_delta
                if not np.all(np.isfinite(perturbed)):
                    raise RuntimeError("renormalized state non-finite")
                actual_distance = float(np.linalg.norm(normalized_delta(perturbed, base, omega_scale)))
                if not np.isclose(actual_distance, delta0, rtol=1e-4, atol=0):
                    raise RuntimeError("renormalization not representable at configured separation")
                row = {"scenario": scenario["id"], "variant": params["variant"],
                       "total_time_s": end, "accumulation_time_s": accumulated_time,
                       "interval_s": end - total_time, "phase": "accumulation" if accumulating else "transient",
                       "distance_before_renormalization": distance, "distance_after_renormalization": actual_distance,
                       "log_growth": growth, "accumulated_log_growth": log_sum,
                       "lambda_s_inv": value}
                rows.append(row)
                total_time = end
                if accumulating and end == boundary:
                    for checkpoint in checkpoints:
                        if boundary == transient + checkpoint:
                            estimates[checkpoint] = value
    except Exception as exc:
        error = str(exc)
    return rows, estimates, error


def classify(estimates, error, params):
    checkpoints = sorted(set(params["checkpoints_s"]))
    values = [estimates.get(float(t)) for t in checkpoints]
    if error:
        return "inconcluso", "integration_failure: " + error
    if len(values) < 2 or any(v is None for v in values):
        return "inconcluso", "need at least two completed checkpoints"
    if any(not math.isfinite(v) for v in values):
        return "inconcluso", "non-finite checkpoint estimate"
    if min(values) < 0 < max(values):
        return "inconcluso", "checkpoint estimates change sign"
    if any(abs(v) <= params["near_zero_threshold"] for v in values):
        return "inconcluso", "checkpoint estimate near zero"
    if any(v <= 0 for v in values):
        return "inconcluso", "non-positive estimate; not evidence of chaos"
    if not agrees(values[-2], values[-1], params):
        return "inconcluso", "last two checkpoints not stabilized"
    return "positivo_estabilizado", "positive checkpoints; last two agree within configured operational tolerance"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--config", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    with args.config.open(encoding="utf-8") as stream:
        config = json.load(stream)
    directory = args.output / "lyapunov"
    directory.mkdir(parents=True, exist_ok=True)
    scenarios = [s for s in config["scenarios"] if s["model"] == "double"]
    options = config["lyapunov"]
    parameters, summaries, checkpoints_table, scenario_rows, issues = [], [], [], [], []
    plot_curves = []
    for scenario in scenarios:
        variants = [("baseline", {})]
        for refinement in config["lyapunov_refinements"].get(scenario["id"], []):
            variants.append((refinement["variant"], {key: value for key, value in refinement.items() if key != "variant"}))
        local = []
        for variant, override in variants:
            print(f"Lyapunov {scenario['id']} {variant}", flush=True)
            params = dict(options, **override, variant=variant)
            record = dict(scenario=scenario["id"], **params)
            record.update(gravity_m_s2=config["gravity"], **config["double"],
                          initial_angles_rad=json.dumps(scenario["angles"]),
                          initial_velocities_rad_s=json.dumps(scenario["velocities"]),
                          initial_direction="first angle", solver="DOP853", state_order="theta1,omega1,theta2,omega2",
                          omega_scale_rad_s=math.sqrt(config["gravity"] / config["double"]["length1"]))
            record["checkpoints_s"] = json.dumps(params["checkpoints_s"])
            parameters.append(record)
            rows, estimates, error = [], {}, None
            try:
                rows, estimates, error = estimate(config, scenario, params)
            except Exception:
                error = traceback.format_exc()
            status, reason = classify(estimates, error, params)
            if error:
                issues.append({"scenario": scenario["id"], "variant": variant, "error": error})
            curve_path = directory / f"{scenario['id']}_{variant}_curve.csv"
            write_csv(curve_path, rows, list(rows[0]) if rows else ["scenario", "variant", "total_time_s", "accumulation_time_s", "lambda_s_inv"])
            write_json(directory / f"{scenario['id']}_{variant}_params.json", record)
            final = rows[-1]["lambda_s_inv"] if rows and rows[-1]["phase"] == "accumulation" else None
            summary = dict(record, lambda_final_s_inv=final,
                           completed_accumulation_s=rows[-1]["accumulation_time_s"] if rows else 0,
                           checkpoint_status=status, status=status, reason=reason,
                           baseline_difference_s_inv=None, refinement_agrees_with_baseline=None,
                           curve=str(curve_path.relative_to(args.output)))
            for checkpoint in sorted(set(params["checkpoints_s"])):
                value = estimates.get(float(checkpoint))
                summary[f"lambda_at_{checkpoint:g}_s_inv"] = value
                checkpoints_table.append(dict(record, accumulation_time_s=checkpoint, lambda_s_inv=value,
                                              status="calculado" if value is not None else "no_disponible"))
            local.append(summary)
            plot_curves.append((scenario["id"], variant, rows))
        baseline = local[0]
        refinement_reasons = []
        for refinement in local[1:]:
            a, b = baseline["lambda_final_s_inv"], refinement["lambda_final_s_inv"]
            consistent = (a is not None and b is not None and a * b > 0 and agrees(a, b, options)
                          and baseline["checkpoint_status"] == "positivo_estabilizado"
                          and refinement["checkpoint_status"] == "positivo_estabilizado")
            refinement["baseline_difference_s_inv"] = b - a if a is not None and b is not None else None
            refinement["refinement_agrees_with_baseline"] = consistent
            if not consistent:
                refinement["status"] = "inconcluso"
                refinement["reason"] += "; refinement does not corroborate baseline"
                refinement_reasons.append(refinement["variant"])
        status, reason = baseline["checkpoint_status"], baseline["reason"]
        if refinement_reasons:
            status = "inconcluso"
            reason += "; refinements not corroborating baseline: " + ", ".join(refinement_reasons)
        baseline["status"], baseline["reason"] = status, reason
        scenario_rows.append(dict(scenario=scenario["id"], status=status, reason=reason,
                                  baseline_lambda_s_inv=baseline["lambda_final_s_inv"],
                                  refinements_checked=len(local) - 1))
        summaries.extend(local)
    write_csv(directory / "parameters.csv", parameters)
    write_csv(directory / "checkpoints.csv", checkpoints_table)
    write_csv(directory / "estimates.csv", summaries)
    write_csv(directory / "scenarios.csv", scenario_rows)
    checkpoint_fields = list(dict.fromkeys(k for row in summaries for k in row if k.startswith("lambda_at_")))
    write_table(args.output, "lyapunov", summaries,
                ["scenario", "variant", "delta0", "tau_s", "transient_s", "accumulation_s", "rtol", "atol"]
                + checkpoint_fields + ["lambda_final_s_inv", "completed_accumulation_s", "baseline_difference_s_inv",
                                       "refinement_agrees_with_baseline", "checkpoint_status", "status", "reason"])
    try:
        if scenarios:
            fig, axes = plt.subplots(1, len(scenarios), figsize=(13, 4), squeeze=False)
            for ax, scenario in zip(axes.flat, scenarios):
                for sid, variant, rows in plot_curves:
                    if sid != scenario["id"]:
                        continue
                    points = [(r["accumulation_time_s"], r["lambda_s_inv"]) for r in rows if r["lambda_s_inv"] is not None]
                    if points:
                        ax.plot(*np.array(points).T, label=variant, linewidth=0.9)
                for checkpoint in options["checkpoints_s"]:
                    ax.axvline(checkpoint, color="0.7", linestyle=":", linewidth=0.7)
                ax.axhspan(-options["near_zero_threshold"], options["near_zero_threshold"], color="0.9")
                ax.axhline(0, color="0.4", linewidth=0.7)
                result = next(r for r in scenario_rows if r["scenario"] == scenario["id"])
                ax.set_title(f"{scenario['id']}: {result['status']}")
                ax.set_xlabel("Accumulation after transient [s]")
                ax.set_ylabel("Finite-time Lyapunov estimate [1/s]")
                ax.grid(alpha=0.25)
                if ax.get_legend_handles_labels()[0]:
                    ax.legend(fontsize=7)
            save_figure(fig, args.output, "lyapunov", "Independent DOP853 renormalized pair; shaded band: operational near-zero region. Baseline/refinement parameters in lyapunov/parameters.csv.")
    except Exception:
        issues.append({"stage": "figures", "error": traceback.format_exc()})
    write_json(args.output / "logs" / "lyapunov_status.json", {
        "status": "parcial" if issues else "ok", "scenarios": scenario_rows, "issues": issues,
        "operational_criteria": __doc__,
        "limitations": ["Finite-distance, finite-time estimates, not a proof of asymptotic chaos.",
                        "D1/D2 have baseline checkpoint checks only; D3 has three separate one-parameter refinements.",
                        "Transient is renormalized but never accumulated; checkpoints are time after transient.",
                        "Intervals ending at checkpoints/transient/final time may be shorter than tau.",
                        "Near-zero, negative, sign-changing, unstable, or uncorroborated D3 results remain inconcluso."]})
    print(f"Lyapunov complete: {len(summaries)} variants, {len(issues)} failures; see lyapunov/estimates.csv", flush=True)


if __name__ == "__main__":
    main()
