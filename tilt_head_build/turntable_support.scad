// turntable_support.scad - 4 edge supports under the turntable deck (owner 2026-12-23: too much flex at the edge).
// The frame ring does NOT turn and the deck does, so these are not struts between the two: each post stands on the frame
// and carries a 608 bearing that the deck's flat underside rolls on (owner has spares). head_glide is a fallback with a
// piece of 4 mm PTFE tube instead of the bearing.
// They sit on the 4 DIAGONAL spokes, so the load goes straight out to the corner bolts.
//
// Base: drops over the spoke rib and the ring rib (located by both; a little glue keeps it down). The head slides up and down
// in the base and is pinched by 2 x M3 x 25 from the side: push it up until it just touches the deck, tighten.
// Per post: base + head + 2 x M3 x 25 + 2 nuts; roller head also 608-2RS + cap + 1 x M3 x 20 or 25 + nut.
//
// Local coordinates: +X = outward along the spoke, Y = across it, origin on the table axis, Z as in turntable270.scad.
use <turntable270.scad>
part = "base";       // [base, head_roller, head_glide, cap, placed, check, control, preview]
head_dz = 0;         // head position for the checks (+-adj)
gap_meas = 68.5;     // ring rib top -> deck underside, measured by the owner 2026-12-23 (67.4 in the drawing)

// from turntable270.scad ("use" does not bring values)
hole_dx = 251.2; hole_dy = 239.9; plate_t = 6; rib_top = 20; rib_w = 5; ring_o = 126; ring_rib_top = 13;
deck_design = 80.4;                          // drawn deck underside
deck_zb = ring_rib_top + gap_meas;           // real one: 81.5
rise = deck_zb - deck_design;
flag_max_r = 98.8;
c = 0.3;             // clearance on the frame's ribs
adj = 4;             // head travel each way

brg_od = 22; brg_id = 8; brg_w = 7;
u0 = 104; back = 4; hd_u = 10; hd_w = 14; lip = 4; slide_c = 0.2;
u1 = u0 + back; u2 = u1 + hd_u;              // head runs u1..u2
base_u1 = 131; base_w = 28; floor_z = 24;
col_w = hd_w + 2 * slide_c + 2 * lip;  col_top = 57;
bolts = [36, 49];
head_z0 = floor_z + adj + 1;
axle_z = deck_zb - brg_od / 2;
$fn = 64;
nut_d = 5.5 / cos(30) + 0.3;
assert(u0 > flag_max_r + 3, "base too close to the homing flag");
echo(str("Deck underside Z ", deck_zb, " (", rise, " above the drawing); roller track r ", u2 + 1, "-", u2 + 1 + brg_w));

module base() difference() {
    union() {
        translate([u0, -base_w / 2, plate_t]) cube([base_u1 - u0, base_w, floor_z - plate_t]);
        translate([u0, -col_w / 2, plate_t]) cube([u2 - u0, col_w, col_top - plate_t]);
        // gussets, base to column sides
        for (s = [-1, 1]) hull() {
            translate([u0, s > 0 ? col_w / 2 - 1 : -base_w / 2, floor_z - 1]) cube([back, (base_w - col_w) / 2 + 1, 1]);
            translate([u0, s > 0 ? col_w / 2 - 1 : -col_w / 2, floor_z + 12]) cube([back, 1, 1]);
        }
    }
    translate([u0 - 1, -rib_w / 2 - c, plate_t - 1]) cube([base_u1 - u0 + 2, rib_w + 2 * c, rib_top - plate_t + 1 + c]);   // spoke rib
    translate([0, 0, plate_t - 1]) difference() {                                                                    // ring rib
        cylinder(r = ring_o + c, h = ring_rib_top - plate_t + 1 + c, $fn = 240);
        translate([0, 0, -1]) cylinder(r = ring_o - rib_w - c, h = 20, $fn = 240);
    }
    translate([u1, -hd_w / 2 - slide_c, floor_z]) cube([hd_u + 1, hd_w + 2 * slide_c, 100]);                          // head channel
    for (z = bolts) translate([u1 + hd_u / 2, 0, z]) rotate([90, 0, 0]) {
        cylinder(d = 3.4, h = 60, center = true);
        translate([0, 0, col_w / 2 - 1.2]) rotate(30) cylinder(d = nut_d, h = 10, $fn = 6);                            // nut, -Y side
    }
}
module head_body(z1) difference() {
    translate([u1, -hd_w / 2, head_z0]) cube([hd_u, hd_w, z1 - head_z0]);
    for (z = bolts) hull() for (d = [-adj, adj]) translate([u1 + hd_u / 2, 0, z + d]) rotate([90, 0, 0])
        cylinder(d = 3.5, h = 40, center = true);
}
module head_roller() difference() {
    union() {
        head_body(axle_z + 6.5);
        translate([u2 - 0.01, 0, axle_z]) rotate([0, 90, 0]) { cylinder(d = 11.5, h = 1); cylinder(d = brg_id - 0.1, h = 1 + brg_w - 0.3); }
    }
    translate([u1 - 1, 0, axle_z]) rotate([0, 90, 0]) { cylinder(d = 3.3, h = 40); rotate(30) cylinder(d = nut_d, h = 1 + 2.8, $fn = 6); }
}
// 4 mm PTFE tube glued into a groove across the top, 1.2 proud
module head_glide() difference() {
    head_body(deck_zb - 1.2);
    translate([u1 - 1, 0, deck_zb - 2]) rotate([0, 90, 0]) cylinder(d = 4.1, h = hd_u + 2);
}
module cap() difference() { cylinder(d = 11.5, h = 1.6); translate([0, 0, -1]) cylinder(d = 3.4, h = 4); }

module bearing() translate([u2 + 1, 0, axle_z]) rotate([0, 90, 0]) difference() { cylinder(d = brg_od, h = brg_w); translate([0, 0, -1]) cylinder(d = brg_id, h = 9); }
module screw_ghosts() translate([u1 - 6, 0, axle_z]) rotate([0, 90, 0]) { cylinder(d = 3, h = 25); translate([0, 0, u2 + 1 + brg_w + 1.3 - u1 + 6]) cylinder(d = 11.5, h = 4); }
module tube() translate([u1, 0, deck_zb - 2]) rotate([0, 90, 0]) cylinder(d = 4, h = hd_u);
diag = atan2(hole_dy, hole_dx);
diags = [diag, 180 - diag, 180 + diag, -diag];
module sweep() translate([0, 0, rise + head_dz]) { rotating(); flag_swept(); }   // every turning part, flag at every angle; the deck is where the heads are
module z_post() { translate([142, -13, plate_t]) cube([25, 26, 85]); }       // Z switch post column + switch, front left

if (part == "base") translate([-u0, 0, -plate_t]) base();
else if (part == "head_roller") lay() head_roller();
else if (part == "head_glide") lay() head_glide();
else if (part == "cap") cap();
else if (part == "check" || part == "control") {
    // must render EMPTY; "control" sinks the base 1 mm, lifts the rollers 1 mm and pushes the heads 0.5 in: must NOT be empty
    k = part == "control" ? 1 : 0;
    for (a = diags) {
        intersection() { rotate(a) translate([0, 0, 0.02 - k]) base(); frame(); }
        intersection() { rotate(a) translate([0, 0, head_dz]) { head_roller(); screw_ghosts(); } union() { frame(); sweep(); } }
        intersection() { rotate(a) base(); sweep(); }
        intersection() { rotate(a) translate([0, 0, head_dz - 0.02 + k]) { bearing(); head_glide(); tube(); } sweep(); }
    }
    intersection() { base(); translate([0.02 - 0.5 * (part == "control" ? 1 : 0), 0, head_dz]) { head_roller(); bearing(); head_glide(); screw_ghosts(); } }
    intersection() { union() { base(); bearing(); screw_ghosts(); } z_post(); }
}
else if (part == "placed") for (a = diags) rotate(a) { base(); head_roller(); }
else {
    color("orange") frame();
    for (a = diags) rotate(a) { color("limegreen") base(); color("dodgerblue") head_roller(); color("silver") bearing(); }
    %translate([0, 0, rise]) translate([0, 0, deck_design]) cylinder(d = 270, h = 8);
}
// heads print lying on their back (inner face down), axle up: (u, y, z) -> (z, -y, u)
module lay() multmatrix([[0, 0, 1, -head_z0], [0, -1, 0, 0], [1, 0, 0, -u1], [0, 0, 0, 1]]) children();
