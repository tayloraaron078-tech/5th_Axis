// Brace for the turntable motor tower (turntable270.scad). The tower is tied to the frame only on the ring side, so belt
// pull folded it toward the table and the belt skipped (owner, 2026-12-22). This wedge fills the gap between the bearing housing and the
// tower's front wall, so the pull goes straight into the housing. No frame reprint.
// Slide it in from the -X side (left, seen from the front), thin end first, until snug. The taper takes up print
// tolerance. It rests on the diagonal ribs; a cable tie through the channel and round the housing keeps it there.
use <turntable270.scad>
// Copied from turntable270.scad (echoed there 2026-12-22); "use" brings the modules, not the values:
hous_r = 16; tw_front = 49.0013; plate_t = 6; rib_h = 14; brg2_z1 = 45.4; washer_t = 1; pul_od = 55;
slot_back = 2; slot_fwd = 12;
$fn = 96;
bpart = "brace";     // [brace, check_frame, check_move, view]

taper = 4;           // deg: 10 mm of slide = 0.7 mm of fit (self-locking)
wall_y = tw_front;          // tower front wall, outer face
br_z0 = plate_t + rib_h + 0.3;        // just above the spoke ribs
br_z1 = brg2_z1 - 1.5;                // below the housing top, clear of the 80T hub
w_wall = 50; w_hous = 36;
tie_w = 5; tie_t = 2.5;               // cable tie channel
slide = 0;

function face_y(x) = hous_r / cos(taper) + x * tan(taper);
module brace() difference() {
    translate([0, 0, br_z0]) linear_extrude(br_z1 - br_z0) polygon([
        [-w_hous / 2, face_y(-w_hous / 2)], [w_hous / 2, face_y(w_hous / 2)],
        [w_wall / 2, wall_y - 10], [w_wall / 2, wall_y], [-w_wall / 2, wall_y], [-w_wall / 2, wall_y - 10]]);
    translate([-50, hous_r + 6, (br_z0 + br_z1) / 2 - tie_w / 2]) cube([100, tie_t, tie_w]);
}
if (bpart == "brace") translate([0, 0, -br_z0]) brace();
else if (bpart == "check_frame")       // must render EMPTY (backed 0.4 off = 0.03 clear of the housing, 0.01 of the wall)
    intersection() { translate([slide - 0.4, -0.01, 0]) brace(); frame(); }
else if (bpart == "check_move")        // must render EMPTY: turning parts and motor, brace slid 10 either way
    for (s = [-10, 10]) intersection() { translate([s, 0, 0]) brace(); union() { rotating(); motor_ghost(-slot_back); motor_ghost(slot_fwd); } }
else if (bpart == "view") { color("orange") frame(); color("dodgerblue") brace(); color("dimgray") motor_ghost(); color("silver", 0.5) translate([0, 0, brg2_z1 + washer_t]) cylinder(d = pul_od, h = 18); }
