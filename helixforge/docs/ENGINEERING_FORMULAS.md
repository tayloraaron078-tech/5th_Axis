# Engineering formulas

Units: mm, N, MPa, g. `d` wire diameter, `D` mean coil diameter, `R` coil radius, `G` shear modulus, `J` torsion constant, `n` active coils.

**None of these results has been compared with a real spring from this printer.**

## Basis labels

| Label | Meaning |
|---|---|
| Theory | Follows from the geometry |
| Estimate | Uses datasheet stiffness and an assumption. Range shown |
| Calibrated | Uses a stiffness fitted to your measured spring |
| Unsupported | Not enough data; no number shown |

## Force and deflection

The wire is cut into small pieces. Each twists under the torque `F R`, giving `d(deflection) = F R^2 ds / (G J)`. For constant R and round wire this is the usual
`k = G d^4 / (8 D^3 n)`. A piece stops moving when its coil touches the next one, which gives the rising force of cones and progressive springs.
Several starts share the load equally.

Ignored: bending and direct shear of the wire (small at normal spring index), friction, end coils rolling, large-angle effects.

## Torsion constant

- Round: `J = pi d^4 / 32`.
- Sharp rectangle: Saint-Venant series.
- Other shapes: Prandtl stress function on a grid, about 2 % error.

If the spring can be wound, `J` and area are those of the **printed bead stack**, not the ideal shape.

## Stress

Round wire: `tau = Kw 16 F R / (pi d^3)`, with the Wahl factor `Kw = (4C - 1)/(4C - 4) + 0.615/C`, `C = D/d`.
Other shapes: straight-bar torsion peak **without** a curvature correction, so the real stress inside the coil is higher.
Stress is nominal, for the smooth shape. Notches between beads raise it locally.

## Safety factor

Shear strength / stress. Without shear data: weakest tensile strength / 1.73 (von Mises). Static, room temperature, dry. **No creep, relaxation, fatigue, heat or moisture.**
Plastic springs do creep: a spring held compressed loses force.

## Shear modulus

1. An active calibration for the same material.
2. A sourced shear modulus.
3. `E / (2 (1 + nu))`. When Poisson's ratio is unknown a range is used, shown as low and high values.
4. Otherwise nothing is calculated.

## Buckling

`L0 < (pi D / 0.5) sqrt(2 (E - G) / (2 G + E))`, flat plates at both ends (Shigley). Isotropic, so a rough guide.

## Volume and mass

Cross-section x wire length, minus what flat ends cut away.

## Calibration

One number is fitted by least squares: the effective `G` of the printed wire. At least 3 points below the solid point. The app warns when a design leaves the tested range
(wire area beyond 0.5 to 2 times, different wire shape, or more than 5 % above the tested stress).
Permanent set, cycles and temperature are stored but not used.

## Engineering mode

Tries round-wire cylinders over wire diameter, coil diameter and coil count with the current material and ends, keeps those within the tolerance and ranks them.
A candidate still has to pass the manufacturing check.

## Material data

Values and their sources are in `crates/helix-core/data/materials.json`. Included: Bambu PLA Basic, PLA Tough, PAHT-CF, PETG HF (no modulus), and Elegoo PLA (printer settings only).
Datasheet moduli come from printed test bars, not from wound beads.
