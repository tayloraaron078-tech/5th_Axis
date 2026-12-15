// octopus_tray.scad - tray for the BTT Octopus Pro V1.1 (H723), 2026-12-15. Not printed yet.
//
// Owner spec (12-15): board 100 x 160, mounting holes 3.12 mm, 90 c-c across the short (100) ends and
// 150 c-c along the long (160) sides. The short ends are open except 8 mm from each corner; the long sides
// stand 25 mm tall. The tray goes on the printer body with command strips (flat underside) or self-tappers
// (4 countersunk holes in the floor, fitted before the board). The board screws to 4 standoffs with M3
// self-tappers (pilot holes), or heat-set inserts if insert_d is set.
//
// Coordinates: origin = board centre on the floor's underside, X along the 160 length, Z up.
// Print floor-down, no supports. PETG or better (driver heat).

part = "tray";        // [tray, preview]

/* [Board] */
board_x = 160; board_y = 100; board_t = 1.6;
hole_dx = 150; hole_dy = 90;
board_gap = 1;        // clearance round the board, each side

/* [Tray] */
floor_t = 3;
wall_t = 3;
wall_h = 25;          // overall height of the walls, measured from the tray's underside
end_stub = 8;         // short-end wall left at each corner, measured from the outside corner

/* [Standoffs] */
standoff_h = 6;       // board underside above the floor top (room for solder joints under the board)
standoff_d = 8;
pilot_d = 2.7;        // M3 self-tapping pilot; insert_d > 0 swaps it for a heat-set insert hole
insert_d = 0;         // e.g. 4.0 for an M3 x 5.7 insert
pilot_floor = 1;      // material left under the pilot (blind hole)

/* [Mounting to the printer] */
mount_holes = [[-40, -20], [40, -20], [-40, 20], [40, 20]];   // under the board, clear of the standoffs
mount_d = 3.6;        // self-tapper shank clearance
mount_head_d = 7.5;   // countersink at the floor top, so the heads sit flush under the board
corner_r = 3;

$fn = 48;

in_x = board_x + 2 * board_gap;  in_y = board_y + 2 * board_gap;
out_x = in_x + 2 * wall_t;       out_y = in_y + 2 * wall_t;
board_z = floor_t + standoff_h;

echo(str("Tray outside ", out_x, " x ", out_y, " x ", wall_h, ". Board underside Z ", board_z,
         ", board top Z ", board_z + board_t, ". End opening ", out_y - 2 * end_stub, " wide."));
assert(end_stub > wall_t, "End stubs shorter than the wall thickness");
assert(wall_h > board_z + board_t, "Walls lower than the board");
for (p = mount_holes) for (sx = [-1, 1], sy = [-1, 1])
    assert(norm(p - [sx * hole_dx / 2, sy * hole_dy / 2]) > (standoff_d + mount_head_d) / 2 + 2,
           "Mounting hole too close to a standoff");

module rrect(x, y, r) offset(r) offset(-r) square([x, y], center = true);

module tray() difference() {
    union() {
        // floor
        linear_extrude(floor_t) rrect(out_x, out_y, corner_r);
        // long sides (full length) and the short-end corner stubs
        linear_extrude(wall_h) difference() {
            rrect(out_x, out_y, corner_r);
            square([in_x, in_y], center = true);
            // open the short ends between the stubs
            for (s = [-1, 1]) translate([s * (in_x / 2 + wall_t / 2), 0])
                square([wall_t + 2, out_y - 2 * end_stub], center = true);
        }
        // standoffs
        for (sx = [-1, 1], sy = [-1, 1]) translate([sx * hole_dx / 2, sy * hole_dy / 2, 0])
            cylinder(d = standoff_d, h = board_z);
    }
    // board screw holes (blind)
    for (sx = [-1, 1], sy = [-1, 1]) translate([sx * hole_dx / 2, sy * hole_dy / 2, pilot_floor])
        cylinder(d = insert_d > 0 ? insert_d : pilot_d, h = board_z);
    // printer mounting holes, countersunk from the top of the floor
    for (p = mount_holes) translate([p[0], p[1], 0]) {
        translate([0, 0, -1]) cylinder(d = mount_d, h = floor_t + 2);
        translate([0, 0, floor_t - (mount_head_d - mount_d) / 2]) cylinder(d1 = mount_d, d2 = mount_head_d, h = (mount_head_d - mount_d) / 2 + 0.01);
    }
}

module board_ghost() difference() {
    translate([0, 0, board_z + board_t / 2]) cube([board_x, board_y, board_t], center = true);
    for (sx = [-1, 1], sy = [-1, 1]) translate([sx * hole_dx / 2, sy * hole_dy / 2, 0]) cylinder(d = 3.12, h = 50);
}

if (part == "preview") { color("orange") tray(); color("green", 0.6) board_ghost(); }
else tray();
