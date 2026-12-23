// z_switch_post.scad - holds the Z endstop (Q5 button switch) beside the turntable deck, 2026-12-22.
// Sits on the FRONT-LEFT diagonal spoke of turntable270's printed frame: a slot straddles the spoke's rib (stops it
// turning) and the corner's M4 bolt clamps the foot. The frame is not changed. Replaces the bed-edge z_switch_bracket.
// Switch: flat on the outer face, BUTTON UP, terminals down, 2 x M2 x 10 self-tapping.
// Local coordinates: +X = outward along the spoke, Y = across it, origin on the table axis, Z as in turntable270.scad
// (0 = frame underside). Prints as it stands, foot on the bed, no support.
use <turntable270.scad>   // frame() for the check
part = "post";       // [post, placed, check, preview]

// from turntable270.scad
hole_dx = 251.2; hole_dy = 239.9; plate_t = 6; rib_top = 20; rib_w = 5; pad_d = 20;
deck_r = 135; pei_top = 90.7;
// Q5 switch (measured, as in turntable270.scad)
sw_l = 19.85; sw_h = 10.5; sw_t = 6.4; btn_up = 4.0; hole_pitch = 9.5; hole_e = 2.85; btn_off = 2.2;

btn_above = 3;       // free button above the PEI top (fully pressed: 2)
col_u0 = 142; col_u1 = 160; col_w = 26;      // column: 7 clear of the deck edge
foot_t = 4;          // under the M4 bolt head: the bolt needs 4 mm more length
rib_c = 0.3;         // clearance each side of the rib
$fn = 64;

bolt_u = norm([hole_dx, hole_dy]) / 2;       // 173.7
ang = 180 + atan2(hole_dy, hole_dx);
rib_end = bolt_u - pad_d / 2 - 2 + rib_w / 2;
face_z = pei_top + btn_above - btn_up;       // switch top face
hole_z = face_z - sw_h + hole_e;
col_top = face_z - 1;
echo(str("Button at u ", col_u1 + sw_t / 2, ": table X/Y offset ", (col_u1 + sw_t / 2) * [cos(ang), sin(ang)],
         ", free top Z ", face_z + btn_up, ", M2 holes Z ", hole_z, ", post height ", col_top - plate_t));

module post() difference() {
    union() {
        translate([col_u0, -col_w / 2, plate_t]) cube([col_u1 - col_u0, col_w, col_top - plate_t]);
        translate([0, 0, plate_t]) linear_extrude(foot_t) hull() {
            translate([col_u1 - 1, -col_w / 2]) square([1, col_w]);
            translate([bolt_u, 0]) circle(d = pad_d);
        }
    }
    translate([col_u0 - 1, -rib_w / 2 - rib_c, plate_t - 1]) cube([rib_end + 0.5 - col_u0 + 1, rib_w + 2 * rib_c, rib_top - plate_t + 1.4]);
    translate([bolt_u, 0, 0]) cylinder(d = 4.5, h = 40);
    for (s = [-1, 1]) translate([col_u1 - 10, s * hole_pitch / 2, hole_z]) rotate([0, 90, 0]) cylinder(d = 1.8, h = 11, $fn = 24);
    for (z = [30, 60]) translate([col_u1 - 5, -col_w / 2 - 1, z]) cube([2, col_w + 2, 4]);   // cable tie slots
}
module sw() { translate([col_u1, btn_off - sw_l / 2, face_z - sw_h]) cube([sw_t, sw_l, sw_h]);
    translate([col_u1 + sw_t / 2 - 1, -1, face_z]) cube([2, 2, btn_up]); }

if (part == "post") translate([-bolt_u, 0, -plate_t]) post();
else if (part == "placed") rotate(ang) post();
else if (part == "check") {      // must render EMPTY
    intersection() { translate([0, 0, 0.02]) rotate(ang) post(); frame(); }
    intersection() { rotate(ang) { post(); sw(); } cylinder(r = deck_r + 3, h = 200); }                   // table, 3 mm out of true
    intersection() { union() { post(); sw(); } translate([bolt_u, 0, plate_t + foot_t + 0.02]) cylinder(d = 8, h = 150); }   // bolt head + driver
    intersection() { post(); translate([0.02, 0, 0]) sw(); }
}
else {
    color("orange") import("turntable270_out/frame.stl");
    color("steelblue") translate([0, 0, 80.4]) import("turntable270_out/deck.stl");
    rotate(ang) { color("limegreen") post(); color("red") sw(); }
}
