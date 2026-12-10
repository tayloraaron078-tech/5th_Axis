// probe_dock.scad - magnetic dock for the FLSUN Q5 probe on the tilt head
// v2, 2026-11-29. NOT printed. Uses tilt_pivot.scad and tilt_switch.scad.
// v1 (pocket the probe's top slid into, magnets in its floor) was printed and failed: the probe's
// magnet is the whole FLOOR of its 3 mm top recess, so the dock's magnets sat 3 mm away. v1 kept as
// probe_dock_v1_pocket.scad/.stl.
//
// The probe sticks on by its own top magnet only while meshing, then comes off. The probe's
// cable stays plugged into Z- (!PA11).
//
// Where it goes (front view, B = 0): LEFT of the hotend. The probe's tall end (magnet on top)
// faces the front, so its cable leaves forward, under the new duct wing and left of the duct.
// Its low end (plunger) reaches back under the cradle and passes under the tilt flag's lug.
//
// Two parts:
//   DUCT v2 (tilt_pivot_duct_probe.stl): the existing blower duct plus a WING on the plate's left
//     edge (left of the blower), with 2 M3 holes. Replaces tilt_pivot_duct.stl.
//   DOCK v2 (probe_dock.stl): a block behind the wing with a BOSS on its underside. The boss goes
//     DOWN into the probe's top recess with 0.5 mm all round (slides in, no friction fit) and carries
//     3 x 5 x 2 mm magnets in its bottom face, right on the probe's magnet floor; they hold the probe.
//     2 x M3 heat-sets in its front face (same place as v1, so the printed duct wing fits);
//     2 x M3x8 through the wing from the front.
// When the plunger touches the bed, it pushes the probe UP against the boss, so the magnets only
// carry the probe's weight. Nothing here moves relative to the hotend.
//
// The probe hangs LOWER than the nozzle (tip_below) so its low end clears the flag's lug. Klipper
// handles that through z_offset (PROBE_CALIBRATE). Never print with the probe attached.
//
// Coordinates as tilt_pivot.scad (pivot coords inside piv()): X right, Z up, d = depth in front
// of the plate face (world Y = -d). The probe model (Q5_probe_model.stl, from the owner's
// Probe.STEP) is only translated: its +x = printer +X, its +y = toward the back, its +z = up.

include <tilt_switch.scad>
show = "none";               // switch off tilt_switch.scad's own output

view = "assembly";           // [assembly, duct, dock, check_b0, check_dock, check_sweep]
B = 0;                       // preview tilt for "assembly"

/* [Probe, from Probe.STEP (probe coordinates)] */
pr_w = 24.3;                 // probe width (its x)
pr_tall_y = 14.1;            // tall end, from its cable face (y = 0)
pr_h = 23.7;                 // tall end height (its z, from the bottom face)
pr_tip_y = 27.4;             // plunger, from the cable face
pr_tip_z = -9.75;            // plunger tip below the bottom face
mag_w = 20.5; mag_l = 10.5;  // probe's magnet recess (x 1.9..22.4, y 1.8..12.3)
mag_y = 7.05;                // its centre, from the cable face

/* [Placement, pivot coords at B = 0] */
x_c = -23;                   // probe centreline (= plunger X)
d_front = 65.0;              // probe cable face depth
tip_below = 7.5;             // plunger tip this far below the nozzle tip

/* [Dock] */
wall = 1.5;                  // body overhang round the probe's top (keeps v1's outside shape)
dock_top = -4;               // dock body top (heatsink top is -3.5, x >= -8)
ins_x = [-31, -17];          // heat-set inserts in the front face (both left of the blower)
ins_z = -8.55;               // = v1, so the printed duct wing's holes line up

/* [Boss into the probe's recess, magnets in its bottom] */
rec_h = 3.0;                 // probe recess depth (Probe.STEP: top 23.7, floor 20.7 = its magnet)
boss_fit = 0.5;              // owner: 0.5 clearance all round, slides in, magnets hold it
boss_extra = 0.2;            // magnet faces reach 0.2 past the recess depth: they always touch; the
                             // probe's top face then hangs 0.2 under the dock's underside
mag_proud = 0.2;             // owner: magnets stand 0.2 proud of the boss's plastic face
mag_dia = 5.2;               // pocket for a 5 mm magnet (printed holes shrink; glue fit)
mag_d = 2.0 - mag_proud;     // pocket depth: 2 mm magnets stand mag_proud out of the boss
mag_x = [-6.1, 0, 6.1];      // all on the probe's magnet floor (centre one over its flush 6 mm screw)
boss_ch = 0.4;               // lead-in chamfer round the boss's bottom edge

/* [Wing on the duct plate] */
wing_x0 = -37.5;             // stays inside the Micro Swiss plate's left edge (x -39)
wing_z0 = -18.5;
rib_w = 3; rib_d = 4.5;      // stiffening rib along the wing's left edge, forward of the plate

// ---------------------------------------------------------------- derived (pivot coords)
z_top = tip_z - tip_below - pr_tip_z + pr_h;     // probe top face (tip is pr_tip_z under the bottom face)
z_bot = z_top - pr_h;                            // probe bottom face (tall end)
px0 = x_c - pr_w / 2;                            // probe x 0 -> printer x
tip_d = d_front - pr_tip_y;
dk_x0 = px0 - wall; dk_x1 = px0 + pr_w + wall;  // same outside as v1
dk_d0 = d_front - pr_tall_y - 0.3 - wall; dk_d1 = plate_d0;   // front face sits on the wing's back face
mag_dc = d_front - mag_y;                         // probe magnet (recess) centre depth
boss_w = mag_w - 2 * boss_fit; boss_l = mag_l - 2 * boss_fit; boss_h = rec_h + boss_extra - mag_proud;   // plastic only; magnets add mag_proud

echo(str("PROBE: tip ", tip_below, " below the nozzle. Klipper offsets x_offset: ", x_c,
         "  y_offset: ", noz_d - tip_d, "  (z_offset from PROBE_CALIBRATE, about ", tip_below + boss_extra, ")"));
echo(str("DOCK: body ", dk_x1 - dk_x0, " x ", dk_d1 - dk_d0, " x ", dock_top - z_top, " mm; boss ",
         boss_w, " x ", boss_l, " x ", boss_h, "; inserts at z ", ins_z));

assert(dk_x1 <= -8 - 0.5, "Dock hits the heatsink");
assert(dk_d1 - dk_d0 > 0 && dk_d0 > 44.5 + 1, "Dock reaches back into the tilt flag");
assert(wing_x0 > -39, "Wing sticks out past the Micro Swiss plate's left edge");
assert(ins_z - insert_lead_d / 2 >= z_top + 1.2 && dock_top - (ins_z + insert_lead_d / 2) >= 1.2,
       "Heat-set inserts too close to the dock's underside or top");
assert(d_front + 2 < plate_d0, "Probe cable strain relief hits the duct plate");
assert(boss_w / 2 - (max(mag_x) + mag_dia / 2) >= 0.8 && boss_l - mag_dia >= 2 * 0.8 &&
       min([for (i = [1 : len(mag_x) - 1]) mag_x[i] - mag_x[i - 1]]) >= mag_dia + 0.8,
       "Magnet pockets too close to each other or the boss's edge");

// ---------------------------------------------------------------- probe ghost (pivot coords)
// hangs boss_extra low on the boss magnets, its top face just under the dock's underside
module probe() translate([px0, -d_front, z_bot - boss_extra]) import("Q5_probe_model.stl", convexity = 6);

// ---------------------------------------------------------------- DOCK (pivot coords)
module dock() difference() {
    union() {
        translate([dk_x0, -dk_d1, z_top]) cube([dk_x1 - dk_x0, dk_d1 - dk_d0, dock_top - z_top]);
        hull() {   // boss, chamfered at the bottom so it finds the recess
            translate([x_c - boss_w / 2, -(mag_dc + boss_l / 2), z_top - boss_h + boss_ch]) cube([boss_w, boss_l, boss_h - boss_ch + 0.01]);
            translate([x_c - boss_w / 2 + boss_ch, -(mag_dc + boss_l / 2 - boss_ch), z_top - boss_h]) cube([boss_w - 2 * boss_ch, boss_l - 2 * boss_ch, 0.01]);
        }
    }
    for (dx = mag_x)
        translate([x_c + dx, -mag_dc, z_top - boss_h - 0.01]) cylinder(d = mag_dia, h = mag_d + 0.01, $fn = 48);
    for (x = ins_x) {
        dcyl(insert_d, dk_d1 - insert_depth, dk_d1 + 1, x, ins_z);
        dcyl(insert_lead_d, dk_d1 - insert_lead_h, dk_d1 + 1, x, ins_z);
    }
}

// ---------------------------------------------------------------- DUCT v2 = duct + wing (pivot coords)
module wing() difference() {
    union() {
        dslab(plate_d0, blower_d0) translate([wing_x0, wing_z0]) square([blower_x0 - wing_x0 + 0.01, blower_top - wing_z0]);
        dslab(blower_d0 - 0.01, blower_d0 + rib_d) translate([wing_x0, wing_z0]) square([rib_w, blower_top - wing_z0]);
    }
    for (x = ins_x) dcyl(m3_clear, plate_d0 - 1, blower_d0 + 1, x, ins_z);
}
module duct_v2() union() { duct(); wing(); }

// ---------------------------------------------------------------- views
if (view == "assembly") {
    rotating(B) {
        color("Orange", 0.5) rotor_env();
        color("Tomato", 0.6) cradle();
        color("DimGray", 0.5) x1e_ghost();
        color("Gold") flag();
        color("Khaki") duct_v2();
        %blower_ghost();
        color("MediumPurple") dock();
        color("SlateGray") probe();
    }
    color("SteelBlue", 0.5) bracket();
    color("MediumSeaGreen") mount();
}
if (view == "duct")    // printed on the plate's back face, like the original duct
    translate([0, 0, -plate_d0]) rotate([-90, 0, 0]) duct_v2();
if (view == "dock")    // printed top face down: boss and magnet pockets face up, no support
    translate([0, 0, dock_top]) rotate([180, 0, 0]) dock();
// should render EMPTY (apart from touching faces): dock against the probe hanging on it
if (view == "check_dock")
    intersection() { dock(); probe(); }
// should render EMPTY: probe and dock/wing against everything that turns with them, at B = 0
if (view == "check_b0")
    piv() intersection() {
        union() { probe(); dock(); wing(); }
        union() { rotor_env(); cradle(); x1e_ghost(); flag(); blower_ghost(); duct(); }
    }
// should render EMPTY: dock + wing (always fitted) against the fixed parts over the whole tilt range
if (view == "check_sweep")
    intersection() {
        union() { bracket(); mount(); }
        union() for (b = [B_trip : 4 : B_max]) rotating(b) { dock(); wing(); }
    }
