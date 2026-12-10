// probe_dock.scad - magnetic dock for the FLSUN Q5 probe on the tilt head
// Draft 1, 2026-11-29. NOT printed or test-fitted. Uses tilt_pivot.scad and tilt_switch.scad.
//
// The probe sticks on by its own top magnet only while meshing, then comes off. The probe's
// cable stays plugged into Z- (!PA11).
//
// Where it goes (front view, B = 0): LEFT of the hotend. The probe's tall end (magnet on top)
// faces the front, so its cable leaves forward, under the new duct wing and left of the duct.
// Its low end (plunger) reaches back under the cradle and passes 1.5 mm under the tilt flag's lug.
//
// Two parts:
//   DUCT v2 (tilt_pivot_duct_probe.stl): the existing blower duct plus a WING on the plate's left
//     edge (left of the blower), with 2 M3 holes. Replaces tilt_pivot_duct.stl.
//   DOCK (probe_dock.stl): a block behind the wing. The probe's top slides up into a pocket on its
//     underside, which locates it in X and Y. Up to six 5 x 2 mm magnets in the pocket floor hold it.
//     2 x M3 heat-sets in its front face; 2 x M3x8 through the wing from the front.
// When the plunger touches the bed, it pushes the probe UP into the pocket floor, so the magnet
// only carries the probe's weight. Nothing here moves relative to the hotend.
//
// The probe hangs LOWER than the nozzle (tip_below) so its low end clears the flag's lug. Klipper
// handles that through z_offset (PROBE_CALIBRATE). Never print with the probe attached.
//
// Coordinates as tilt_pivot.scad (pivot coords inside piv()): X right, Z up, d = depth in front
// of the plate face (world Y = -d). The probe model (Q5_probe_model.stl, from the owner's
// Probe.STEP) is only translated: its +x = printer +X, its +y = toward the back, its +z = up.

include <tilt_switch.scad>
show = "none";               // switch off tilt_switch.scad's own output

view = "assembly";           // [assembly, duct, dock, plug, check_b0, check_plug, check_sweep]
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
fit = 0.3;                   // pocket clearance per side
pocket_h = 3;                // how far the probe top sits up inside the pocket
lead = 0.8;                  // lead-in chamfer at the pocket mouth
wall = 1.5;
dock_top = -4;               // dock body top (heatsink top is -3.5, x >= -8)
// 2026-11-29 owner: round 5 x 2 mm magnets (on hand) instead of one block magnet. Six pockets in a
// 3 x 2 grid over the probe's own magnet; fill as many as it takes to hold the probe. Glue them,
// all the same way up, the face that ATTRACTS the probe's magnet facing out.
mag_dia = 5.2;               // pocket for a 5 mm magnet (printed holes shrink; glue fit)
mag_d = 2.1;                 // pocket depth: 2 mm magnet sits 0.1 below the floor, never proud
mag_dx = [-6.5, 0, 6.5];     // pocket centres along X, from the probe centreline
mag_dd = [-3.1, 3.1];        // ...and along the depth, from the probe magnet's centre
ins_x = [-31, -17];          // heat-set inserts in the front face (both left of the blower)

/* [Magnet plug, glued into the printed dock] */
// 2026-11-29 owner: the probe's magnet is at the FLOOR of its 3 mm top recess, so magnets in the dock
// floor sat 3 mm away. The plug fills the recess: its top glues to the dock's pocket floor, its
// bottom carries the magnets right onto the probe's magnet. Lets the printed dock (inserts in) stay.
mrec_h = 3.0;                 // probe recess depth (Probe.STEP: top 23.7, floor 20.7)
mplug_fit = 0.25;             // clearance per side in the recess
mplug_extra = 0.2;            // plug stands 0.2 proud of the probe's top face, so magnets always touch
mplug_mag_d = 2.0;            // magnet pockets in the plug's bottom: 2 mm magnets flush
mplug_mx = [-6.3, 0, 6.3];    // all three on the probe magnet (the recess floor); centre one over its flush 6 mm screw head
mplug_ch = 0.3;               // lead-in chamfer round the plug's bottom edge

/* [Wing on the duct plate] */
wing_x0 = -37.5;             // stays inside the Micro Swiss plate's left edge (x -39)
wing_z0 = -18.5;
rib_w = 3; rib_d = 4.5;      // stiffening rib along the wing's left edge, forward of the plate

// ---------------------------------------------------------------- derived (pivot coords)
z_top = tip_z - tip_below - pr_tip_z + pr_h;     // probe top face (tip is pr_tip_z under the bottom face)
z_bot = z_top - pr_h;                            // probe bottom face (tall end)
px0 = x_c - pr_w / 2;                            // probe x 0 -> printer x
tip_d = d_front - pr_tip_y;
// pocket (around the tall end's top)
pk_x0 = px0 - fit; pk_x1 = px0 + pr_w + fit;
pk_d0 = d_front - pr_tall_y - fit; pk_d1 = d_front + fit;
pk_z0 = z_top - pocket_h;
dk_x0 = pk_x0 - wall; dk_x1 = pk_x1 + wall;
dk_d0 = pk_d0 - wall; dk_d1 = plate_d0;           // front face sits on the wing's back face
ins_z = (z_top + mag_d + dock_top) / 2;
mag_dc = d_front - mag_y;                         // magnet centre depth
mplug_w = mag_w - 2 * mplug_fit; mplug_l = mag_l - 2 * mplug_fit; mplug_h = mrec_h + mplug_extra;

echo(str("PROBE: tip ", tip_below, " below the nozzle. Klipper offsets x_offset: ", x_c,
         "  y_offset: ", noz_d - tip_d, "  (z_offset from PROBE_CALIBRATE, about ", tip_below, ")"));
echo(str("PROBE: top face at z ", z_top, ", low end top at z ", z_bot + 7.2,
         ", tall end d ", d_front - pr_tall_y, "..", d_front, ", low end back to d ", d_front - 32));
echo(str("DOCK: ", dk_x1 - dk_x0, " x ", dk_d1 - dk_d0, " x ", dock_top - pk_z0, " mm; inserts at z ", ins_z));

assert(dk_x1 <= -8 - 0.5, "Dock hits the heatsink");
assert(dk_d1 - dk_d0 > 0 && dk_d0 > 44.5 + 1, "Dock reaches back into the tilt flag");
assert(wing_x0 > -39, "Wing sticks out past the Micro Swiss plate's left edge");
assert(ins_z - insert_lead_d / 2 >= z_top + mag_d + 1.2 && dock_top - (ins_z + insert_lead_d / 2) >= 1.2,
       "Heat-set inserts too close to the magnet recess or the dock top");
assert(d_front + 2 < plate_d0, "Probe cable strain relief hits the duct plate");
assert(min([for (i = [1 : len(mag_dx) - 1]) mag_dx[i] - mag_dx[i - 1]]) >= mag_dia + 1 &&
       mag_dd[1] - mag_dd[0] >= mag_dia + 1, "Magnet pockets closer than 1 mm apart");
assert(abs(mag_dx[0]) + mag_dia / 2 <= pr_w / 2 + fit - 1 &&
       max([for (d = mag_dd) abs(d)]) + mag_dia / 2 + (d_front - mag_y) <= pk_d1 - 1 &&
       (d_front - mag_y) - max([for (d = mag_dd) abs(d)]) - mag_dia / 2 >= pk_d0 + 1,
       "Magnet pockets run into the pocket walls");
assert(mplug_w / 2 - (max(mplug_mx) + mag_dia / 2) >= 0.8 && mplug_l - mag_dia >= 2 * 0.8 &&
       min([for (i = [1 : len(mplug_mx) - 1]) mplug_mx[i] - mplug_mx[i - 1]]) >= mag_dia + 0.8,
       "Plug magnet pockets too close to each other or the plug's edge");
assert(mplug_h - mplug_mag_d >= 1, "Plug roof over the magnets under 1 mm");

// ---------------------------------------------------------------- probe ghost (pivot coords)
// sits mplug_extra low: it hangs on the plug magnets, its top face just under the pocket floor
module probe() translate([px0, -d_front, z_bot - mplug_extra]) import("Q5_probe_model.stl", convexity = 6);

// ---------------------------------------------------------------- DOCK (pivot coords)
module dock() difference() {
    translate([dk_x0, -dk_d1, pk_z0]) cube([dk_x1 - dk_x0, dk_d1 - dk_d0, dock_top - pk_z0]);
    // pocket + lead-in
    translate([pk_x0, -pk_d1, pk_z0 - 1]) cube([pk_x1 - pk_x0, pk_d1 - pk_d0, z_top - pk_z0 + 1]);
    hull() {
        translate([pk_x0, -pk_d1, pk_z0 + lead]) cube([pk_x1 - pk_x0, pk_d1 - pk_d0, 0.01]);
        translate([pk_x0 - lead, -(pk_d1 + lead), pk_z0 - 0.01]) cube([pk_x1 - pk_x0 + 2 * lead, pk_d1 - pk_d0 + 2 * lead, 0.01]);
    }
    // 5 x 2 magnet pockets, centred over the probe's own magnet
    for (dx = mag_dx, dd = mag_dd)
        translate([x_c + dx, -(mag_dc + dd), z_top - 0.01]) cylinder(d = mag_dia, h = mag_d + 0.01, $fn = 48);
    // heat-set inserts in the front face
    for (x = ins_x) {
        dcyl(insert_d, dk_d1 - insert_depth, dk_d1 + 1, x, ins_z);
        dcyl(insert_lead_d, dk_d1 - insert_lead_h, dk_d1 + 1, x, ins_z);
    }
}

// ---------------------------------------------------------------- MAGNET PLUG (pivot coords)
module plug() difference() {
    hull() {
        translate([x_c - mplug_w / 2, -(mag_dc + mplug_l / 2), z_top - mplug_h + mplug_ch]) cube([mplug_w, mplug_l, mplug_h - mplug_ch]);
        translate([x_c - mplug_w / 2 + mplug_ch, -(mag_dc + mplug_l / 2 - mplug_ch), z_top - mplug_h]) cube([mplug_w - 2 * mplug_ch, mplug_l - 2 * mplug_ch, 0.01]);
    }
    for (dx = mplug_mx)
        translate([x_c + dx, -mag_dc, z_top - mplug_h - 0.01]) cylinder(d = mag_dia, h = mplug_mag_d + 0.01, $fn = 48);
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
        color("Orchid") plug();
        color("SlateGray") probe();
    }
    color("SteelBlue", 0.5) bracket();
    color("MediumSeaGreen") mount();
}
if (view == "duct")    // printed on the plate's back face, like the original duct
    translate([0, 0, -plate_d0]) rotate([-90, 0, 0]) duct_v2();
if (view == "dock")    // printed top face down: pocket and recess open upward, no support
    translate([0, 0, dock_top]) rotate([180, 0, 0]) dock();
if (view == "plug")    // printed glue face down: magnet pockets open upward, no support
    translate([0, 0, z_top]) rotate([180, 0, 0]) plug();
// should render EMPTY: plug against the probe hanging on it, and against the dock
if (view == "check_plug")
    intersection() { plug(); union() { probe(); dock(); } }
// should render EMPTY: probe and dock/wing against everything that turns with them, at B = 0
if (view == "check_b0")
    piv() intersection() {
        union() { probe(); dock(); plug(); wing(); }
        union() { rotor_env(); cradle(); x1e_ghost(); flag(); blower_ghost(); duct(); }
    }
// should render EMPTY: dock + wing (always fitted) against the fixed parts over the whole tilt range
if (view == "check_sweep")
    intersection() {
        union() { bracket(); mount(); }
        union() for (b = [B_trip : 4 : B_max]) rotating(b) { dock(); wing(); }
    }
