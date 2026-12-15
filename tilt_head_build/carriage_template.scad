// carriage_template.scad - check print for the Y carriage's 4 bed-mount holes (C-axis turntable frame)
// 2026-12-14. Print it, lay it on the bare Y carriage and drop M4 bolts through all 4 holes.
//
// The hole spacing came from a tape measure (owner, 2026-12-14): Y (front-back, the Y travel) 9 9/16" =
// 242.9 mm c-c, X 9 13/16" = 249.2 mm c-c; owner revised to X 251.2 x Y 239.9 (12-14). The holes are M4 clearance (the stock levelling knobs were the
// nuts). Template holes are 4.4 mm, so an M4 has 0.2 mm play each side: if all 4 bolts drop in square,
// the numbers are good to ~0.3 mm. If not, note which way and how far each hole is off (the 1 mm ticks
// beside each hole help) and the frame uses the corrected spacing.
//
// Open rectangle only: the carriage's wheel and belt screws (heads up to 6.75 mm) are inside it, so the
// template lies flat on the carriage. Corner gussets keep it square (a bare rectangle could shear into a
// parallelogram and hide an error). V-notches mark the X and Y centre lines = the table axis.
//
// Size ~262 x 256 mm: too big for the CR-10 (bed off anyway); print on the H2S. PLA, 0.2 layers, 100 %
// infill or 4+ walls, flat. Let it cool on the plate before removing.

hole_dx = 251.2;    // X (side to side), c-c (owner 12-14: was 249.2 by tape)
hole_dy = 239.9;    // Y (front to back), c-c (owner 12-14: was 242.9 by tape)
hole_d  = 4.4;
boss_d  = 13;
bar_w   = 10;
t       = 3;
gusset  = 40;       // corner gusset leg
notch   = 4;        // centre-line V-notch depth
tick_l  = 3; tick_w = 0.6; tick_h = 0.6; tick_n = 3;   // 1 mm ticks either side of each hole, X and Y

$fn = 64;
hx = hole_dx / 2; hy = hole_dy / 2;

module frame2d() {
    difference() {
        union() {
            // 4 bars on the hole lines
            for (s = [-1, 1]) {
                translate([-hx, s * hy - bar_w / 2]) square([hole_dx, bar_w]);
                translate([s * hx - bar_w / 2, -hy]) square([bar_w, hole_dy]);
            }
            for (sx = [-1, 1], sy = [-1, 1]) {
                translate([sx * hx, sy * hy]) circle(d = boss_d);
                // gusset: triangle in the inside corner
                polygon([[sx * hx, sy * hy],
                         [sx * (hx - gusset), sy * hy],
                         [sx * hx, sy * (hy - gusset)]]);
            }
        }
        for (sx = [-1, 1], sy = [-1, 1]) translate([sx * hx, sy * hy]) circle(d = hole_d);
        // centre-line notches on the outer edges
        for (s = [-1, 1]) {
            translate([0, s * (hy + bar_w / 2)])
                polygon([[-notch, 0], [notch, 0], [0, -s * notch]]);
            translate([s * (hx + bar_w / 2), 0])
                polygon([[0, -notch], [0, notch], [-s * notch, 0]]);
        }
    }
}

module ticks() {
    // raised 1 mm ticks on the inside of each hole, along X and along Y (read hole misfit against them)
    for (sx = [-1, 1], sy = [-1, 1]) translate([sx * hx, sy * hy, t])
        for (i = [-tick_n : tick_n]) {
            // ticks along X, on the bar beside the hole (inboard in X)
            translate([-sx * (boss_d / 2 + 2) + i, -sy * 0, 0])
                translate([-tick_w / 2, sy > 0 ? -bar_w / 2 : bar_w / 2 - tick_l, 0])
                    cube([tick_w, tick_l, tick_h]);
            // ticks along Y, on the side bar beside the hole (inboard in Y)
            translate([0, -sy * (boss_d / 2 + 2) + i, 0])
                translate([sx > 0 ? -bar_w / 2 : bar_w / 2 - tick_l, -tick_w / 2, 0])
                    cube([tick_l, tick_w, tick_h]);
        }
}

module labels() {
    translate([-55, -hy + 0.5, t]) linear_extrude(0.6)
        text("FRONT  (-Y)", size = 5, halign = "center", valign = "center");
    translate([55, -hy + 0.5, t]) linear_extrude(0.6)
        text(str("X ", hole_dx, "  Y ", hole_dy), size = 4.5, halign = "center", valign = "center");
}

linear_extrude(t) frame2d();
ticks();
labels();
