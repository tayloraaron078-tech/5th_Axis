// probe_dock.scad - dock for the FLSUN Q5 probe on the tilt head
// v3, 2026-11-29. NOT printed. Uses tilt_pivot.scad and tilt_switch.scad.
// v1 (pocket round the probe's top, magnets in its floor): magnets 3 mm from the probe's magnet.
// v2 (boss into the recess, 3 x 5x2 magnets): owner judged the hold too weak; the probe would get
// knocked off before it triggers. Both kept (probe_dock_v1_pocket.*, probe_dock_v2_boss.*).
// v3 uses the probe's ORIGINAL FLSUN mount piece (owner's Probe.STEP, solid 2 -> Q5_probe_mount_model.stl):
// a tongue that fills the probe's recess, a 24 x 14 plate, and two 4.15 mm posts with M3 threads,
// 10 apart. The dock grips the two posts in pockets and 2 x M3x10 go down through its top into them.
// The probe sticks to that piece exactly as on the Q5, only while meshing; its cable stays on Z- (!PA11).
//
// Where it goes (front view, B = 0): LEFT of the hotend. The probe's tall end (magnet on top)
// faces the front, so its cable leaves forward, under the duct wing and left of the duct.
// Its low end (plunger) reaches back under the cradle and passes under the tilt flag's lug.
//
// Two parts:
//   DUCT v2 (tilt_pivot_duct_probe.stl, printed): the blower duct plus a WING on the plate's left
//     edge with 2 M3 holes. Unchanged.
//   DOCK v3 (probe_dock.stl): block behind the wing. Post pockets in its underside, 2 M3 clearance
//     holes from its top. 2 x M3 heat-sets in its front face at the same place as v1/v2, so the
//     printed wing fits; 2 x M3x8 through the wing from the front.
// Fit the original piece to the dock on the bench (M3x10 from the top), then bolt the dock to the wing.
//
// The probe hangs LOWER than the nozzle (tip_below) so its low end clears the flag's lug. Klipper
// handles that through z_offset (PROBE_CALIBRATE). Never print with the probe attached.
//
// Coordinates as tilt_pivot.scad (pivot coords inside piv()): X right, Z up, d = depth in front
// of the plate face (world Y = -d). The probe model (Q5_probe_model.stl, from the owner's
// Probe.STEP) is only translated: its +x = printer +X, its +y = toward the back, its +z = up.

include <tilt_switch.scad>
show = "none";               // switch off tilt_switch.scad's own output

view = "assembly";           // [assembly, duct, dock, check_b0, check_dock, check_dock_b0, check_sweep]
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

/* [Original Q5 mount piece, probe coords as drawn in Probe.STEP] */
op_drop = 13.0;              // the STEP draws it 13 above its seated place (tongue 33.7 -> recess floor 20.7)
op_post = [[7.15, 7.05], [17.15, 7.05]];   // post centres (its x, y)
op_post_d = 4.15;            // post diameter
op_post_top = 46.7;          // post tops (as drawn)
op_plate_top = 39.2;         // plate top (as drawn)

/* [Dock] */
wall = 1.5;                  // body overhang round the probe's top (same outside as v1/v2)
ins_x = [-31, -17];          // heat-set inserts in the front face (both left of the blower)
ins_z = -8.55;               // = v1/v2, so the printed duct wing's holes line up
post_fit = 0.2;              // clearance per side round the posts
post_lead = 0.8;             // lead-in chamfer at the pocket mouths
under_gap = 0.5;             // dock underside above the piece's plate
roof = 5;                    // dock above the post tops: M3x10 then has 5 mm in each post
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
post_z = z_bot + op_post_top - op_drop;           // post tops (= probe top face + 10)
dock_bot = z_bot + op_plate_top - op_drop + under_gap;
dock_top = post_z + roof;
pocket_r = op_post_d / 2 + post_fit;
function post_x(p) = px0 + p[0];
function post_dd(p) = d_front - p[1];

echo(str("PROBE: tip ", tip_below, " below the nozzle. Klipper offsets x_offset: ", x_c,
         "  y_offset: ", noz_d - tip_d, "  (z_offset from PROBE_CALIBRATE, about ", tip_below, ")"));
echo(str("DOCK v3: ", dk_x1 - dk_x0, " x ", dk_d1 - dk_d0, " x ", dock_top - dock_bot, " mm, z ", dock_bot, "..", dock_top,
         "; posts at x ", [for (p = op_post) post_x(p)], " d ", post_dd(op_post[0]), ", tops z ", post_z, "; inserts at z ", ins_z));

assert(dk_x1 <= -8 - 0.5, "Dock hits the heatsink");
assert(dock_top <= blk_z0 - 2, "Dock runs into the duct block above it");
assert(dk_d1 - dk_d0 > 0 && dk_d0 > 44.5 + 1, "Dock reaches back into the tilt flag");
assert(wing_x0 > -39, "Wing sticks out past the Micro Swiss plate's left edge");
assert(ins_z - insert_lead_d / 2 >= dock_bot + 1.2 && dock_top - (ins_z + insert_lead_d / 2) >= 1.2,
       "Heat-set inserts too close to the dock's underside or top");
assert(dk_d1 - insert_depth - (post_dd(op_post[0]) + pocket_r) >= 0.8, "Heat-set inserts break into the post pockets");
assert(d_front + 2 < plate_d0, "Probe cable strain relief hits the duct plate");

// ---------------------------------------------------------------- probe ghost (pivot coords)
module probe() translate([px0, -d_front, z_bot]) import("Q5_probe_model.stl", convexity = 6);
// original FLSUN mount piece, seated in the probe's recess
module op() translate([px0, -d_front, z_bot - op_drop]) import("Q5_probe_mount_model.stl", convexity = 6);

// ---------------------------------------------------------------- DOCK (pivot coords)
module dock() difference() {
    translate([dk_x0, -dk_d1, dock_bot]) cube([dk_x1 - dk_x0, dk_d1 - dk_d0, dock_top - dock_bot]);
    for (p = op_post) translate([post_x(p), -post_dd(p), 0]) {
        translate([0, 0, dock_bot - 1]) cylinder(r = pocket_r, h = post_z - dock_bot + 1, $fn = 48);       // post pocket
        translate([0, 0, dock_bot - 0.01]) cylinder(r1 = pocket_r + post_lead, r2 = pocket_r, h = post_lead, $fn = 48);
        translate([0, 0, post_z - 1]) cylinder(d = m3_clear, h = roof + 2, $fn = 24);                     // M3 down into the post
    }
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
        color("Silver") op();
        color("SlateGray") probe();
    }
    color("SteelBlue", 0.5) bracket();
    color("MediumSeaGreen") mount();
}
if (view == "duct")    // printed on the plate's back face, like the original duct
    translate([0, 0, -plate_d0]) rotate([-90, 0, 0]) duct_v2();
if (view == "dock")    // printed top face down: post pockets face up, no support
    translate([0, 0, dock_top]) rotate([180, 0, 0]) dock();
// should render EMPTY: dock against the original mount piece and the probe
if (view == "check_dock")
    intersection() { dock(); union() { op(); probe(); } }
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
// should render EMPTY: the dock alone (no imported meshes, so CGAL copes) against everything that turns with it, B = 0
if (view == "check_dock_b0")
    piv() intersection() {
        dock();
        union() { rotor_env(); cradle(); x1e_ghost(); flag(); blower_ghost(); duct(); }
    }
