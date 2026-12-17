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

## Verification

```sh
cargo fmt --all -- --check
cargo check --locked
cargo test --locked
```
