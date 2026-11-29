// Robin Nano V1.3 -> CR-10S Pro electronics-box adapter plate
// 2026-11-25. Plastic plate: screws down onto the 4 stock standoffs (old 77 x 93 pattern),
// the Robin Nano screws onto 4 raised bosses (76 x 102 pattern).
// Stock-screw heads sit in counterbores, flush or below the top face, so no metal sits
// under the new board. Print in PETG/ASA (electronics box gets warm), 100% or 4+ walls.

/* [Hole patterns, centre to centre (mm)] */
old_dx = 77;    // stock standoffs, short side
old_dy = 93;    // stock standoffs, long side
new_dx = 76;    // Robin Nano, short side
new_dy = 102;   // Robin Nano, long side

/* [Board placement relative to the old pattern] */
// The two patterns nearly coincide: same orientation and centred, each new hole lands only
// ~4.5 mm from an old screw. Shift the board sideways (or rotate it) so they clear.
board_shift_x = 7.5;    // mm, along the short side (>= ~6.9 needed for a 1 mm gap)
board_shift_y = 0;      // mm, along the long side
board_rotate_90 = false; // true = turn the board 90 degrees instead (connectors face differently)

/* [Plate] */
plate_t = 4;            // plate thickness
margin = 6;             // material around the outermost holes
frame_w = 13;           // width of the frame bars (centre is open for airflow and less plastic)

/* [Stock screws (into the old standoffs)] */
old_hole_d = 3.4;       // M3 clearance
old_head_d = 6.5;       // M3 pan/cap head + clearance
old_head_depth = 2.6;   // counterbore depth (head ends flush or below the top)

/* [Board bosses] */
boss_h = 5;             // gap under the board (clears through-hole pins on its back)
boss_d = 6;             // fits inside the board's plated ring around each hole (keeps clear of parts)
// Board screws: M3 x 6 or M3 x 8 from the top, through the board's plated hole into the boss.
// M3 x 10 is too long (would bottom out). The screw touching the plated ring is normal.
boss_hole_d = 2.8;      // 2.8 = M3 self-tapping into plastic; 4.0 = M3 heat-set insert
min_clearance = 1.0;    // required gap between a counterbore and a boss (checked below)

$fn = 48;

old_pts = [for (sx=[-1,1], sy=[-1,1]) [sx*old_dx/2, sy*old_dy/2]];
new_pts_raw = [for (sx=[-1,1], sy=[-1,1])
    board_rotate_90 ? [sx*new_dy/2, sy*new_dx/2] : [sx*new_dx/2, sy*new_dy/2]];
new_pts = [for (p=new_pts_raw) [p[0]+board_shift_x, p[1]+board_shift_y]];

// Clearance check: every boss must clear every counterbore.
function dist(a,b) = sqrt(pow(a[0]-b[0],2)+pow(a[1]-b[1],2));
closest = min([for (o=old_pts, n=new_pts) dist(o,n)]);
gap = closest - old_head_d/2 - boss_d/2;
echo(str("Closest old-screw to board-boss centres: ", closest, " mm; edge gap: ", gap, " mm"));
assert(gap >= min_clearance, str("Boss hits a screw counterbore (gap ", gap,
    " mm). Increase board_shift_x / board_shift_y or set board_rotate_90."));

all_pts = concat(old_pts, new_pts);
xmin = min([for (p=all_pts) p[0]]) - margin;
xmax = max([for (p=all_pts) p[0]]) + margin;
ymin = min([for (p=all_pts) p[1]]) - margin;
ymax = max([for (p=all_pts) p[1]]) + margin;

module rounded_rect(x0,y0,x1,y1,r) {
    hull() for (x=[x0+r,x1-r], y=[y0+r,y1-r]) translate([x,y]) circle(r=r);
}

difference() {
    union() {
        // frame with an open centre
        linear_extrude(plate_t) difference() {
            rounded_rect(xmin, ymin, xmax, ymax, 4);
            rounded_rect(xmin+frame_w, ymin+frame_w, xmax-frame_w, ymax-frame_w, 3);
        }
        // pads so every hole has solid material even if it sits in the open centre
        for (p=all_pts) translate([p[0],p[1],0]) cylinder(d=boss_d+4, h=plate_t);
        // board bosses
        for (p=new_pts) translate([p[0],p[1],0]) cylinder(d=boss_d, h=plate_t+boss_h);
    }
    // stock screws: through hole + counterbore from the top
    for (p=old_pts) translate([p[0],p[1],0]) {
        translate([0,0,-1]) cylinder(d=old_hole_d, h=plate_t+2);
        translate([0,0,plate_t-old_head_depth]) cylinder(d=old_head_d, h=old_head_depth+1);
    }
    // board screw holes (stop 0.8 mm short of the bottom face so nothing pokes through)
    for (p=new_pts) translate([p[0],p[1],0.8]) cylinder(d=boss_hole_d, h=plate_t+boss_h);
}
