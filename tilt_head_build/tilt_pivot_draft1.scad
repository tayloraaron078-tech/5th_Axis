// CR-10S Pro tilt head - belt-reduced pivot for the Bambu X1E hotend
// Draft 1, 2026-11-26. NOT printed or test-fitted. Values marked GUESS / ASSUMED must be
// measured before printing (see the list printed by echo and the notes at the bottom).
//
// How it works: the old extruder motor (on the Micro Swiss plate, filament guides cut off)
// drives a 20T GT2 pulley. An OPEN piece of GT2 belt runs down to a printed sector (rotor);
// each belt end is clamped on the rotor, so no closed loop is needed. The rotor turns on two
// 625 bearings on a fixed M5 bolt in the bracket. The hotend cradle bolts to the rotor's front
// and is a separate part, so another hotend can be swapped in later.
// Belt tension: the bracket's 4 motor-screw holes are slotted; slide the bracket down, tighten.
//
// Coordinates: origin = motor shaft centre on the plate's FRONT face. X right, Z up (seen from
// the front). "d" = depth in front of the plate face (world Y = -d).

part = "assembly"; // [assembly, bracket, rotor, cap, cradle]
B = 0;             // preview tilt (deg); + = nozzle swings toward +X

/* [Plate and motor] */
pivot_drop = 80;      // motor shaft -> pivot centre
plate_bottom_z = -69; // measured: shaft 69 mm above the plate's bottom edge
plate_right_x = 20;   // measured: shaft 20 mm from the right edge
nema_pitch = 31;      // NEMA17 screw square
shaft_out = 20;       // measured: shaft length in front of the plate face
ecc_x = -8.4;         // GUESS: bottom-wheel eccentric nut centre (assumed at plate centre)
ecc_z = -62;          // GUESS
ecc_dia = 11;         // GUESS (nut + washer)
ecc_h = 6;            // GUESS: how far it sticks out of the plate face

/* [Bracket] */
frame_w = 40; frame_t = 6; frame_open = 26; slot_travel = 4;
spine_w = 12; spine_x = 6; spine_t = 6;
boss_r = 12; boss_len = 12; nub_d = 7.5; nub_h = 1;   // nub touches only the bearing inner race
m5_clear = 5.3; m5_head_af = 8; m5_head_depth = 4;
m3_clear = 3.4; m3_pilot = 2.8;

/* [Rotor / belt] */
brg_od = 16; brg_w = 5; brg_n = 2; brg_fit = 0.15;   // 625 bearings (from a spare V-wheel)
hub_od = 24; nut_pocket_d = 12; nut_pocket_len = 7;
rotor_gap = 1.5;
rim_r = 24;           // rim radius (belt tooth tips sit on it)
flange_h = 1.5; wall = 1.5; groove_w = 7;
belt_pld = 1.0;       // rim -> belt pitch line (approx.; calibrate rotation_distance anyway)
pulley_pitch_r = 6.366; // 20T GT2
tilt_min = -80; tilt_max = 40; wrap_margin = 6;
lug_len = 14; lug_depth = 6; groove_pitch = 2; n_grooves = 4;
cap_t = 4; cap_heel = 0.43; cap_screw_s = 11.5;
mount_r = 12.5; insert_d = 4.0; insert_depth = 6; flange_r = 17;

/* [Cradle] */
cradle_t = 6; counterbore_d = 6.2; counterbore_h = 3.2; hs_clear = 1;

/* [X1E hotend] */
tab_len = 18; tab_th = 7.5; tab_h = 7;            // measured
hole_pitch = 7;                                     // measured (~6.8-7)
hole1_from_end = 5.5;    // ASSUMED: holes centred on the tab's length
noz_from_end = 7.5;      // ASSUMED: nozzle axis 7.5 mm from the tab's end
tab_top_to_tip = 44.65;  // measured overall height (assumed tab top -> nozzle tip)
tab_screw_pilot = 2.2;   // M2.5 self-tapping; tab holes are ~3 mm, check what passes
heatsink_w = 25; heatsink_d = 15; heatsink_h = 18.5; // measured
fan_s = 25.3; fan_t = 10;                           // measured
sock_x = 13.8; sock_y = 14.8; sock_h = 19.5; tip_out = 2.5; // measured
tab_z = 0;               // tab-hole height relative to the pivot (0 = shortest arm)

$fn = 64;

// ---------------------------------------------------------------- derived
pivot_z = -pivot_drop;
pitch_r = rim_r + belt_pld;
ratio = pitch_r / pulley_pitch_r;
tan_ang = asin((pitch_r - pulley_pitch_r) / pivot_drop);
c_r = tan_ang - tilt_max - wrap_margin;        // right belt clamp (rotor angle)
c_l = 180 - tan_ang - tilt_min + wrap_margin;  // left belt clamp
lug_ang = atan(lug_len / rim_r);
lug_gap = (c_r - lug_ang) - (c_l + lug_ang - 360);
brg_d0 = boss_len + nub_h;
brg_d1 = brg_d0 + brg_n * brg_w;
rot_d0 = boss_len + rotor_gap;
disc_d1 = brg_d1 + 0.5;
groove_d0 = rot_d0 + wall;
groove_d1 = groove_d0 + groove_w;
belt_d = (groove_d0 + groove_d1) / 2;
rot_d1 = brg_d1 + nut_pocket_len;
cradle_d0 = rot_d1;
cradle_d1 = cradle_d0 + cradle_t;
noz_d = cradle_d1 + hs_clear + max(heatsink_w, fan_s) / 2;
tab_d0 = noz_d - tab_th / 2;
tab_d1 = tab_d0 + tab_th;
tab_x0 = -noz_from_end;
tip_z = tab_z + tab_h / 2 - tab_top_to_tip;     // pivot coordinates
lug_reach = sqrt(rim_r * rim_r + lug_len * lug_len) + cap_heel + cap_t;
bolt_len = brg_d1 + 1 + 5 - m5_head_depth;      // under-head length to the end of the nyloc

echo(str("Reduction ", ratio, ":1  ->  [manual_stepper tilt] rotation_distance: ", 360 / ratio));
echo(str("Tilt per microstep (1/16): ", 360 / 3200 / ratio, " deg = ",
         2 * PI * (-tip_z) / 3200 / ratio, " mm at the nozzle"));
echo(str("Pivot -> nozzle tip (arm): ", -tip_z, " mm"));
echo(str("Nozzle tip ", -(pivot_z + tip_z - plate_bottom_z), " mm below the plate's bottom edge, ",
         noz_d, " mm in front of the plate face"));
echo(str("Belt plane (pulley tooth centre): ", belt_d, " mm in front of the plate face (shaft is ", shaft_out, ")"));
echo(str("Belt clamps at ", c_r, " / ", c_l, " deg; gap between clamp lugs ", lug_gap, " deg"));
echo(str("Pivot bolt: M5 x ", bolt_len, " (or the next size up) + washer + nyloc"));

assert(lug_gap >= 4, "Belt clamp lugs overlap: shorten lug_len or reduce the tilt range");
assert(spine_x - spine_w / 2 >= ecc_x + ecc_dia / 2 + 1, "Bracket spine hits the eccentric nut");
assert(norm([ecc_x, ecc_z - pivot_z]) >= boss_r + ecc_dia / 2 + 1, "Pivot boss hits the eccentric nut");
assert(groove_d1 <= disc_d1 - wall + 0.01, "Belt groove too wide for the rotor");
assert(noz_d - max(heatsink_w, fan_s) / 2 >= cradle_d1 + 0.5, "Heatsink/fan hits the cradle plate");
assert(-tip_z > lug_reach + 5, "Rotor would hang lower than the nozzle at B=0");

// ---------------------------------------------------------------- helpers
module dslab(d0, d1) translate([0, -d0, 0]) rotate([90, 0, 0]) linear_extrude(d1 - d0) children();
module dcyl(dia, d0, d1, x = 0, z = 0, fn = 0)
    translate([x, -d0, z]) rotate([90, 0, 0]) cylinder(d = dia, h = d1 - d0, $fn = fn > 0 ? fn : $fn);

function lugs() = [[c_r, -1], [c_l, 1]];
function uvec(c) = [cos(c), sin(c)];
function tvec(c, dir) = dir * [-sin(c), cos(c)];

// ---------------------------------------------------------------- bracket (fixed)
module bracket() {
    difference() {
        union() {
            dslab(0, frame_t) square(frame_w, center = true);
            dslab(0, spine_t) translate([spine_x - spine_w / 2, pivot_z])
                square([spine_w, -frame_w / 2 + 1 - pivot_z]);
            dcyl(2 * boss_r, 0, boss_len, 0, pivot_z);
            dcyl(nub_d, boss_len - 0.01, boss_len + nub_h, 0, pivot_z);
        }
        dcyl(frame_open, -1, frame_t + 1);
        for (sx = [-1, 1], sz = [-1, 1]) dslab(-1, frame_t + 1)
            hull() for (o = [-1, 1]) translate([sx * nema_pitch / 2, sz * nema_pitch / 2 + o * slot_travel / 2])
                circle(d = m3_clear);
        dcyl(m5_clear, -1, boss_len + nub_h + 1, 0, pivot_z);
        dcyl(m5_head_af / cos(30) + 0.4, -1, m5_head_depth, 0, pivot_z, 6);
    }
}

// ---------------------------------------------------------------- rotor (pivot coordinates)
module lug2d(c, dir) {
    u = uvec(c); t = tvec(c, dir); P = rim_r * u;
    polygon([P - lug_depth * u, P + lug_len * t - lug_depth * u, P + lug_len * t, P]);
}
module above_seat2d(c, dir) {
    u = uvec(c); t = tvec(c, dir); P = rim_r * u;
    polygon([P, P + (lug_len + 5) * t, P + (lug_len + 5) * t + 10 * u, P + 10 * u]);
}
module seat_grooves2d(c, dir) {
    u = uvec(c); t = tvec(c, dir); P = rim_r * u;
    for (k = [0 : n_grooves - 1]) let(s = 1.5 + k * groove_pitch)
        polygon([P + (s - 0.55) * t + 0.01 * u, P + (s + 0.55) * t + 0.01 * u,
                 P + (s + 0.55) * t - 0.85 * u, P + (s - 0.55) * t - 0.85 * u]);
}
module radial_hole(c, dir, dia) {
    u = uvec(c); t = tvec(c, dir); Q = rim_r * u + cap_screw_s * t;
    translate([Q[0], -belt_d, Q[1]]) rotate([0, atan2(-u[0], -u[1]), 0])
        translate([0, 0, -cap_t - 2]) cylinder(d = dia, h = cap_t + 2 + lug_depth + 3);
}
module rotor() {
    difference() {
        union() {
            dcyl(hub_od, rot_d0, rot_d1);
            dcyl(2 * (rim_r + flange_h), rot_d0, disc_d1);
            dcyl(2 * flange_r, disc_d1 - 0.01, rot_d1);
            for (L = lugs()) dslab(rot_d0, disc_d1) lug2d(L[0], L[1]);
        }
        dslab(groove_d0, groove_d1) difference() { circle(r = rim_r + flange_h + 1); circle(r = rim_r); }
        for (L = lugs()) {
            dslab(rot_d0 - 1, disc_d1 + 0.01) above_seat2d(L[0], L[1]);
            dslab(rot_d0 - 1, disc_d1 + 0.01) seat_grooves2d(L[0], L[1]);
            radial_hole(L[0], L[1], m3_pilot);
        }
        dcyl(brg_od + brg_fit, rot_d0 - 1, brg_d1);
        dcyl(nut_pocket_d, brg_d1 - 0.01, rot_d1 + 1);
        for (a = [45 : 90 : 315])
            dcyl(insert_d, rot_d1 - insert_depth, rot_d1 + 1, mount_r * cos(a), mount_r * sin(a));
    }
}

// belt clamp cap, local frame: x = along the seat, y = height above the seat, z = depth
module cap_local() {
    th = disc_d1 - rot_d0;
    difference() {
        linear_extrude(th) union() {
            translate([0, cap_heel]) square([lug_len, cap_t]);
            translate([9.5, 0]) square([lug_len - 9.5, cap_heel + 0.01]);
        }
        translate([cap_screw_s, -1, th / 2]) rotate([-90, 0, 0]) cylinder(d = m3_clear, h = cap_t + 3);
    }
}
module cap_placed(c, dir) {
    u = uvec(c); t = tvec(c, dir); P = rim_r * u;
    multmatrix([[t[0], u[0], 0, P[0]], [0, 0, -1, -rot_d0], [t[1], u[1], 0, P[1]], [0, 0, 0, 1]])
        cap_local();
}

// ---------------------------------------------------------------- cradle (pivot coordinates)
module cradle() {
    difference() {
        union() {
            dcyl(2 * flange_r, cradle_d0, cradle_d1);
            dslab(cradle_d1 - 0.01, tab_d0)
                translate([tab_x0 - 1.5, tab_z - tab_h / 2]) square([tab_len + 3, tab_h + 2]);
        }
        for (a = [45 : 90 : 315]) {
            dcyl(m3_clear, cradle_d0 - 1, cradle_d1 + 1, mount_r * cos(a), mount_r * sin(a));
            dcyl(counterbore_d, cradle_d1 - counterbore_h, cradle_d1 + 1, mount_r * cos(a), mount_r * sin(a));
        }
        for (i = [0, 1])
            dcyl(tab_screw_pilot, tab_d0 - 9, tab_d0 + 1, tab_x0 + hole1_from_end + i * hole_pitch, tab_z);
    }
}

// ---------------------------------------------------------------- reference ghosts
module x1e_ghost() {
    tb = tab_z - tab_h / 2;
    translate([tab_x0, -tab_d1, tb]) cube([tab_len, tab_th, tab_h]);
    translate([-heatsink_d / 2, -(noz_d + heatsink_w / 2), tb - heatsink_h]) cube([heatsink_d, heatsink_w, heatsink_h]);
    translate([heatsink_d / 2, -(noz_d + fan_s / 2), tb - fan_s]) cube([fan_t, fan_s, fan_s]);
    translate([-sock_x / 2, -(noz_d + sock_y / 2), tip_z + tip_out]) cube([sock_x, sock_y, sock_h]);
    dcyl(2, noz_d - 1, noz_d + 1, 0, 0); // marks the nozzle axis depth at pivot height
    translate([0, -noz_d, tip_z]) cylinder(d1 = 0.8, d2 = 5, h = tip_out);
}
module plate_ghost() {
    dslab(-6, 0) {
        translate([plate_right_x - 56.8, plate_bottom_z]) square([56.8, 44]);   // GUESS outline
        translate([plate_right_x - 45, plate_bottom_z + 44]) square([45, 50]);
    }
    translate([-21, 6, -21]) cube([42, 40, 42]);           // motor behind the plate
    dcyl(ecc_dia, 0, ecc_h, ecc_x, ecc_z);                 // eccentric nut (GUESS)
}
module belt_ghost() {
    for (s = [-1, 1]) dslab(groove_d0, groove_d1) hull() {
        translate([s * pulley_pitch_r * cos(tan_ang), pulley_pitch_r * sin(tan_ang)]) circle(d = 1.4);
        translate([s * pitch_r * cos(tan_ang), pivot_z + pitch_r * sin(tan_ang)]) circle(d = 1.4);
    }
    dcyl(2 * pulley_pitch_r, groove_d0, groove_d1);        // 20T pulley teeth
}

module assembly() {
    color("SteelBlue") bracket();
    translate([0, 0, pivot_z]) rotate([0, -B, 0]) {
        color("Orange") rotor();
        for (L = lugs()) color("Gold") cap_placed(L[0], L[1]);
        color("Tomato") cradle();
        color("DimGray") x1e_ghost();
    }
    color("Black") belt_ghost();
    %plate_ghost();
}

if (part == "assembly") assembly();
if (part == "bracket") rotate([-90, 0, 0]) bracket();
if (part == "rotor") translate([0, 0, -rot_d0]) rotate([-90, 0, 0]) rotor();
if (part == "cradle") translate([0, 0, -cradle_d0]) rotate([-90, 0, 0]) cradle();
if (part == "cap") cap_local();   // print 2

// NOT IN THIS DRAFT (next iteration, once the basics fit):
//  - probe mount on the cradle (probe tip must reach further from the pivot than the rotor
//    lugs/caps, ~lug_reach + margin, so it is the lowest point at the deploy angle)
//  - tilt endstop switch + flag, and a hard stop a few degrees past it
