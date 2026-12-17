# Pendulum

A Rust/raylib pendulum simulation. The original single pendulum and phase diagram
are shown at startup. Press Tab to switch to a double-pendulum comparison of RK4
and Euler-Cromer. Each comparison grid shows five pendulums with slightly different initial angles.
Both panels advance with the same fixed timestep of 0.005 seconds. Long frame
stalls are capped at 0.25 seconds of simulation catch-up.

Each comparison panel reports the mean absolute energy change from each
pendulum's own initial energy: `mean(abs(E(t) - E(0)))`. This is neither a
percentage nor the difference between the panels. Energy includes both bobs'
kinetic energy, their velocity coupling, and gravitational potential energy.
The potential-energy zero follows the reference model, so total energy can be
negative. Positive masses and lengths are assumed; the double pendulums have no
damping.

## Recorded Results

The measured delivery is indexed in [results/entrega/README.md](results/entrega/README.md).
Its manifest records numerical implementation commit
`719f5cc29708346c5d4ce33cf9a92bec37ff979c` and the exact configuration/environment.

- All 84 base cases reached 60 s with finite exported data: 48 single, 36 double.
- All 756 benchmark samples completed and exceeded 20 ms; these measure repeated
  2-second integrations, not the base trajectories' runtime.
- Of 84 short-window angular RMSE metrics, 80 are usable and 4 are reference-limited.
- Double-pendulum horizons: 22 observed, 13 not observed in the interval, and 1
  limited by reference validity. D3's verified reference prefix ends at 8.98 s.
- Lyapunov D1 and D2 remain inconclusive. D3's baseline estimate at 200 s is
  approximately 1.4246 s^-1, with three corroborating refinements under the
  documented operational criteria. This is finite-time evidence, not a proof
  of asymptotic chaos.

Completing a finite trajectory does not imply numerical accuracy or energy
conservation; in particular, Euler exhibits substantial long-term energy drift.
The index links all raw data, tables, 10 figures in PNG and PDF (20 files), logs,
and limitations.

## Run

```sh
cargo run --release --locked
```

Raylib builds through Cargo and requires a C/C++ toolchain, CMake, libclang,
and the platform's graphics development libraries. Running requires an OpenGL
display.

## Controls

- Tab: switch between the original pendulum and the comparison. Inactive simulations retain their state and do not advance.
- W/S: increase/decrease the single pendulum's initial angle.
- D/A: increase/decrease its initial angular velocity.
- E/Q: increase/decrease its initial damping.
- R: apply those initial conditions and clear the phase diagram.
- Space: pause or resume the comparison.
- Hold `+`/`=` or keypad `+`: zoom in.
- Hold `-` or keypad `-`: zoom out.
- Escape: close the window.

The window is resizable; the comparison grids follow the window dimensions.
Comparison zoom remains available while paused. Both original screens are
retained; comparison and timing code lives in `src/comparison.rs` and
`src/clock.rs`.

## Shared Numerical Engine

Physical states, integrators and energy use `f64`, with gravity 9.81 m/s^2.
Only visual coordinates are converted to Raylib's `f32`. The shared library
exports `pendulum::Pendulum` and `double_pendulum::DoublePendulum`.

The single pendulum supports Euler, Euler-Cromer, velocity-Verlet (zero damping
only), and RK4. Its `energy(mass)` uses zero potential at the downward
equilibrium. The double supports Euler, Euler-Cromer, and RK4, retaining zero
potential at pivot height. Euler-Cromer here is a velocity-first update, not a
claim of a canonical symplectic scheme for the coupled double pendulum.

Raylib is optional behind the default `gui` feature. The library can be compiled
and tested without graphics dependencies:

```sh
cargo check --locked --lib --no-default-features
cargo test --locked --lib --no-default-features
```

## Experiments

The configuration in `configs/experiments.json` defines six scenarios and 84
method/step combinations. The experimental binary calls the same physical
integrators as the GUI, without frame timing or Raylib dependencies.

```sh
cargo build --release --locked --no-default-features --bin experiments
python3 scripts/run_experiments.py --config configs/experiments.json --output results/entrega
```

The controller builds once in release mode, then runs cases serially. Commit
source/configuration changes before execution: the manifest records the code
commit and the controller rejects a dirty numerical implementation. Use
`--resume` to reuse complete recorded cases with identical source/configuration;
`--skip-build` reuses an already-built release binary. `--skip-benchmarks` skips
new measurements without removing existing benchmark evidence on resume.

Every trajectory includes its initial state and samples every 0.02 s. The CSV
schema is `time_s,theta1_rad,omega1_rad_s,theta2_rad,omega2_rad_s,energy_j`;
second-arm fields are empty for the single pendulum. Times are integer-step
multiples and numbers retain `f64` precision. Failures preserve the valid prefix,
including its final valid endpoint, and remain in `runs.csv` with an explicit
status. JSON summaries record energy maxima over **all** physical steps.

Benchmarks measure repeated **2-second integrations**, not the 60-second
trajectories. Each has a calibration, one warmup block, and nine measured samples
of at least 20 ms. Timing includes resets, `black_box`, integrator calls,
bookkeeping and finite-state checks, but excludes energy, I/O, rendering, Python,
calibration, retries and warmup. Samples that cannot meet the timing target or
whose integration fails remain explicitly marked rather than ranked as valid.
`benchmarks.csv` retains raw times, repetitions, effective step counts and retries.

The binary also accepts individual named-argument runs, for example:

```sh
target/release/experiments --model single --method verlet --step 0.005 --duration 0.1 --sample-interval 0.02 --angle1 1 --output single.csv --summary single.json
```

Masses and lengths default to 1 in SI units, velocities and damping to zero,
and gravity is fixed at 9.81 m/s^2. Verlet is rejected for the double pendulum
and for a damped single pendulum.

## Independent Analysis

Python 3 with NumPy, SciPy and Matplotlib is required. The tested package
versions are in `scripts/requirements.txt`; install them in a virtual environment
if they are not already available.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install -r scripts/requirements.txt
python3 scripts/analyze.py --input results/entrega
```

When using the virtual environment, replace `python3` in all experiment commands
with `.venv/bin/python`. Analysis uses SciPy elliptic functions for the simple
pendulum and independently derived mass-matrix equations with DOP853 for the
double. It saves both tolerance levels and their discrepancy. The double's
verified reference prefix ends before their normalized distance reaches 1e-3;
this operational agreement criterion is not a guarantee of global accuracy.

Angular RMSE, maximum error and observed convergence orders use the complete
0--2 s window and wrapped angular differences. Reference discrepancies exceeding
10% of a measured error mark that metric `limitada_por_referencia`; such metrics
are not used to rank accuracy or infer convergence. A valid short-window metric
can belong to a trajectory that fails later in the 60-second run; both statuses
remain recorded. The cost-versus-accuracy graph uses the cost of the same
2-second integration, not just cost per step. Energy maxima come from all Rust
steps, while plotted energy curves use the exported samples.

`metrics.csv`, `references/`, `tables/` and PNG/PDF figures are written under the
chosen results directory. Missing or failed cases are retained with explicit
statuses, including incomplete windows and final off-grid failure endpoints.

## Horizons and Lyapunov

For the double pendulum, the numerical horizon is a normalized distance above
0.1 sustained for 0.1 s, restricted to the verified reference prefix. An
unconfirmed or unobserved crossing is not reported as a horizon of 60 s.
`horizons.csv` distinguishes observed crossings, observation limits, failed
executions and unreliable references.

Lyapunov uses an independent DOP853 base/perturbed pair, renormalized every
0.5 s at normalized separation 1e-7. The 20-second transient is excluded from
accumulation; estimates at 100 and 200 seconds and three separate D3 refinements
are retained. Parameters, near-zero/stabilization criteria and refinements are
explicit in `configs/experiments.json`. Near-zero, sign-changing, unstable or
uncorroborated values remain `inconcluso`; finite-time positive estimates are
not proofs of asymptotic chaos.

Run every stage, or repeat analysis stages without rerunning trajectories:

```sh
python3 scripts/run_experiments.py --config configs/experiments.json --output results/entrega --all
python3 scripts/analyze.py --input results/entrega
python3 scripts/lyapunov.py --config results/entrega/config.json --output results/entrega
python3 scripts/summarize.py --input results/entrega
```

The controller preserves completed outputs if a later stage fails. It records
the committed code SHA, exact configuration, environment, commands and statuses,
then generates a results index even for partial runs. CSV, Markdown tables and
PNG/PDF figures remain under `results/entrega/`, including inconclusive results.
The index distinguishes missing stages from executed but inconclusive analyses.

## Verification

```sh
cargo fmt --all -- --check
cargo check --locked
cargo test --locked
```
