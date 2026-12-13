// turntable.scad - rotary table (C axis) for the tilt-head CR-10S Pro
// Draft 1, 2026-12-11. NOT printed or test-fitted.
//
// How it works: a spare Q5 NEMA17 stands shaft-up in a tower beside the table. Its 20T pulley
// drives the owner's 260 mm closed 2GT loop (130 T, 6 mm) round an 80T rim on the rotating hub:
// 4:1, so rotation_distance = 360 / 4 = 90 deg per motor turn (calibrate by measurement: the
// tilt's printed 76T rim ran 3.4 % "large" because the belt rode high on the printed teeth).
// The hub turns on 2 x 608-2RS on a fixed M8 bolt, ~29 mm apart so the table can't rock. The
// LOWER bearing carries all the downward load (shoulder above it). The table disc screws onto
// the hub top and covers the M8 nyloc. Nothing on the table is wired, so C can turn without
// limit. Homing: a cam bump on the hub presses the spare button switch (C + NC, as Z and tilt)
// on the way round; home in the direction that climbs the steep face.
//
// Parts (print the hub in PETG or better; the base sits on the 60 C bed: PETG minimum):
//   base   - post for the bolt, motor tower with tension slots, switch pedestal, 4 x M4 bed bolts.
//            The printed base is also the drilling template: mark the bed through its 4 holes.
//   hub    - bearings, 80T rim, belt flanges, homing cam, 4 heat-sets for the table
//   table  - the print surface (126 mm), centred on the hub top
//   spacer - inner-race spacer tube between the bearings
//
// Motor: socket facing +Y (back). The pocket is open at the back from the bed up to the deck underside, so
// the plug and cable come straight out behind the base.
//
// Coordinates: origin = table axis on the bed surface, Z up, motor at +Y (behind the table, so the
// head's tilt in XZ never swings toward it).
//
// MEASURE BEFORE PRINTING (owner, on the spare motor): motor_len and pulley_tc below.

part = "assembly";   // [assembly, base, hub, table, spacer, section]

/* [Measure on the spare Q5 motor] */
motor_len = 39.4;    // measured on the spare Q5 motor (owner, 2026-12-12); + 2 mm x 22 mm pilot boss (fits the deck slot)
pulley_tc = 12;      // measured ~12 (owner, 2026-12-12); the pulley can move +6 / -4 on the shaft to match the belt

/* [Belt and pulleys] */
loop_t = 130;        // 260 mm loop / 2 mm pitch
big_t = 80; small_t = 20;
gt2_pld = 0.254;     // pitch line -> tooth tip (same as tilt_pivot.scad)
gt2_tooth_h = 0.85;  // groove depth: tilt rim was 0.75 and the belt rode high, so a bit deeper
gt2_groove_r = 0.65; // tilt rim was 0.60
belt_w = 6; rim_w = 7.5; fl_t = 1.2; fl_h = 1.6;   // rim width, belt flange thickness / height
slot_back = 2; slot_fwd = 8;   // motor travel toward / away from the table. Prototype 2026-12-13: +2 was barely
                               // enough to tension the 260 loop, so the travel now runs mostly AWAY from the hub

/* [Bearings and bolt] */
brg_od = 22; brg_id = 8; brg_w = 7; brg_fit = 0.15;   // 608-2RS
nub_d = 11.5;        // touches only the inner race
bolt_head_d = 15.5; bolt_head_h = 6;   // M8 hex head recess (13 AF)
nut_rec_d = 23; nut_rec_h = 11;        // M8 nyloc + washer, socket room; >= brg_od so the top bearing goes in from above

/* [Layout] */
base_t = 6;
post_d = 26; post_top = 10; brg1_z = 12;   // post body top; lower bearing bottom (on the nub)
motor_clear = 0.6;   // motor back cap above the bed surface (motor drops through a pocket in the base)
deck_t = 4;
wall_t = 5;
hub_wall = 3;
cam_z0 = 14; cam_h = 6; cam_r0 = 16.5; cam_lift = 1.2; cam_steep = 4; cam_ramp = 25;   // deg
sw_gap = 0.4;        // free button tip -> cam base circle (slots give +-2): bump presses 0.8
table_d = 126; table_t = 5;   // r 63: clears the 20T pulley (y >= 65.6 with the motor slid in) by 2.6
ins_d = 4.0; ins_depth = 6; ins_r = 17;   // M3 heat-sets in the hub top (as the tilt rotor)
corner_hole = 4.5;   // M4 through the base, magnetic sheet and the 5 mm bed (owner, 2026-12-12): M4 x 20
                     // from the top with a washer, washer + nyloc under the bed

/* [Switch] (same part as Z and tilt: 19.85 x 10.5 x 6.4, button 4 up / 3 pressed) */
sw_l = 19.85; sw_h = 10.5; sw_t = 6.4; btn_up = 4.0; btn_dn = 3.0;
hole_pitch_sw = 9.5; hole_e_sw = 2.85; btn_off = 2.2; m2_tap = 1.8;

$fn = 96;

// ---------- derived ----------
P = 2;
big_pr = big_t * P / (2 * PI);          // 25.465
small_pr = small_t * P / (2 * PI);      // 6.366
L = loop_t * P;
function belt_len(c) = 2 * c + PI * (big_pr + small_pr) + pow(big_pr - small_pr, 2) / c;
function solve_c(lo, hi, n) = n == 0 ? (lo + hi) / 2
    : (belt_len((lo + hi) / 2) > L ? solve_c(lo, (lo + hi) / 2, n - 1) : solve_c((lo + hi) / 2, hi, n - 1));
motor_y = solve_c(40, 120, 40);         // ~77.7 for 260 mm
rim_r = big_pr - gt2_pld;

deck_z0 = motor_clear + motor_len;      // motor flange face = deck underside
belt_z = deck_z0 + pulley_tc;           // belt centre plane
rim_z0 = belt_z - rim_w / 2; rim_z1 = belt_z + rim_w / 2;
hub_z0 = brg1_z;
hub_z1 = rim_z1 + fl_t + 1.5;           // hub top = table underside - gap
brg2_z = hub_z1 - nut_rec_h - brg_w;    // upper bearing bottom
table_z0 = hub_z1;
table_z1 = table_z0 + table_t;
spacer_l = brg2_z - (brg1_z + brg_w);
bolt_l = (hub_z1 - 1.5) - bolt_head_h;  // head underside to just under the hub top
motor_s = 42.3; motor_hole = 31 / 2;
tower_x = motor_s / 2 + 0.5;
tower_y0 = motor_y - motor_s / 2 - slot_back - 2;
tower_y1 = motor_y + motor_s / 2 + slot_fwd + 2;
hole_y_back = 95.8;   // fixed (prototype base = drilling template); was tower_y1 - 7 with the old slots
holes = [[-24, -20], [24, -20], [-tower_x - wall_t - 5, hole_y_back], [tower_x + wall_t + 5, hole_y_back]];
sw_y = -(cam_r0 + sw_gap + btn_up);     // switch body face toward the hub (button points +Y)

echo(str("Motor shaft at Y ", motor_y, " (260 mm loop). Belt plane Z ", belt_z,
         ". Table top Z ", table_z1, " above the bed surface."));
echo(str("Bolt: M8 x ", ceil(bolt_l / 5) * 5, " or longer (needs ", bolt_l, "). Spacer ", spacer_l,
         ". Bearing spacing ", brg2_z - brg1_z, " mm."));
echo(str("Teeth on the 20T: ", small_t * (0.5 - asin((big_pr - small_pr) / motor_y) / 180)));
assert(spacer_l >= 10, "Bearings too close: raise the belt plane or shorten the nut recess");
assert(cam_z0 + cam_h <= rim_z0 - fl_t - (big_pr + fl_h - brg_od / 2 - hub_wall) - 1, "Cam runs into the cone under the lower belt flange");
assert(motor_y - motor_s / 2 - slot_back > rim_r + fl_h + 2, "Motor body hits the hub's belt flange");

// ---------- 2D helpers ----------
module gt2_rim2d() difference() {
    circle(r = rim_r, $fn = big_t * 4);
    for (i = [0 : big_t - 1]) rotate(i * 360 / big_t) hull() {
        translate([rim_r - gt2_tooth_h + gt2_groove_r, 0]) circle(r = gt2_groove_r, $fn = 24);
        translate([rim_r + 0.2, 0]) square([0.4, 2 * gt2_groove_r + 0.3], center = true);
    }
}
// homing cam: base circle + a bump with a steep face at 0 deg and a ramp back over cam_ramp deg
function cam_r(a) = a < 0 || a > cam_steep + cam_ramp ? cam_r0
    : a < cam_steep ? cam_r0 + cam_lift * a / cam_steep
    : cam_r0 + cam_lift * (1 - (a - cam_steep) / cam_ramp);
module cam2d() polygon([for (i = [0 : 359]) let(a = i) [cam_r(a) * cos(a - 90), cam_r(a) * sin(a - 90)]]);
module slot2d(len, d) hull() for (y = [0, len]) translate([0, y]) circle(d = d, $fn = 32);

// ---------- parts ----------
module base() difference() {
    union() {
        linear_extrude(base_t) hull() {   // floor
            circle(r = cam_r0 + 20);
            for (h = holes) translate(h) circle(r = 6);
            translate([-tower_x - wall_t, tower_y0]) square([2 * (tower_x + wall_t), tower_y1 - tower_y0]);
        }
        cylinder(d = post_d, h = post_top);                         // post
        cylinder(d = nub_d, h = brg1_z);                            // nub on the inner race
        for (s = [-1, 1]) translate([s > 0 ? tower_x : -tower_x - wall_t, tower_y0, 0])
            cube([wall_t, tower_y1 - tower_y0, deck_z0 + deck_t]);  // tower walls
        translate([-tower_x - wall_t, tower_y0, deck_z0])
            cube([2 * (tower_x + wall_t), tower_y1 - tower_y0, deck_t]);   // deck
        translate([btn_off - sw_l / 2 - 3, sw_y - sw_h - 3, 0])
            cube([sw_l + 6, sw_h + 9, cam_z0 + cam_h / 2 - sw_t / 2]);     // switch pedestal
    }
    // bolt + head recess from below
    translate([0, 0, -1]) cylinder(d = brg_id + 0.4, h = brg1_z + 2);
    translate([0, 0, -1]) cylinder(d = bolt_head_d, h = bolt_head_h + 1, $fn = 6);
    // motor pocket: the motor hangs from the deck and drops through the floor. Open at the BACK (+Y) for the
    // motor plug and cable: fit the motor with its socket facing +Y; the cable leaves over the bed behind the base
    translate([-tower_x, tower_y0 + 1, -1]) cube([2 * tower_x, tower_y1 - tower_y0 + 10, deck_z0 + 1]);
    // deck: shaft boss slot + 4 M3 slots (motor slides in Y to tension the belt)
    translate([0, motor_y - slot_back, deck_z0 - 1]) linear_extrude(deck_t + 2) {
        slot2d(slot_back + slot_fwd, 23);
        for (x = [-1, 1], y = [-1, 1]) translate([x * motor_hole, y * motor_hole]) slot2d(slot_back + slot_fwd, 3.4);
    }
    // switch: 2 x M2 self-tap pilots in radial slots (+-2) for setting the trip
    for (s = [-1, 1]) translate([btn_off + s * hole_pitch_sw / 2, sw_y - sw_h + hole_e_sw - 2, 4])
        linear_extrude(cam_z0) slot2d(4, m2_tap);
    // the hub's sweep must stay clear
    translate([0, 0, post_top + 0.8]) cylinder(r = cam_r0 + cam_lift + 0.8, h = 100);
    // 4 x M4 through-bolts into the bed
    for (p = holes) translate([p[0], p[1], -1]) cylinder(d = corner_hole, h = base_t + 2, $fn = 24);
}

module hub() difference() {
    union() {
        translate([0, 0, hub_z0]) cylinder(r = brg_od / 2 + hub_wall, h = hub_z1 - hub_z0);   // body
        translate([0, 0, cam_z0]) linear_extrude(cam_h) cam2d();                              // homing cam
        translate([0, 0, rim_z0]) linear_extrude(rim_w) gt2_rim2d();                          // 80T rim
        for (z = [rim_z0 - fl_t, rim_z1]) translate([0, 0, z]) cylinder(r = big_pr + fl_h, h = fl_t);   // flanges
        translate([0, 0, rim_z1 + fl_t]) cylinder(r = ins_r + 4.5, h = hub_z1 - rim_z1 - fl_t);       // top boss
        cone_h = big_pr + fl_h - (brg_od / 2 + hub_wall);   // 45 deg under the lower flange: prints upright
        translate([0, 0, rim_z0 - fl_t - cone_h]) cylinder(r1 = brg_od / 2 + hub_wall, r2 = big_pr + fl_h, h = cone_h);
    }
    translate([0, 0, hub_z0 - 1]) cylinder(d = brg_od + brg_fit, h = brg_w + 1);      // lower bearing (from below)
    translate([0, 0, brg2_z]) cylinder(d = brg_od + brg_fit, h = hub_z1);           // upper bearing + nut recess (from above)
    translate([0, 0, brg2_z + brg_w]) cylinder(d = nut_rec_d, h = hub_z1);
    translate([0, 0, hub_z0]) cylinder(d = 17, h = hub_z1);                         // clear bore between the bearings
    for (a = [45 : 90 : 359]) rotate(a) translate([ins_r, 0, hub_z1 - ins_depth])
        cylinder(d = ins_d, h = ins_depth + 1, $fn = 24);
}

module table() difference() {
    translate([0, 0, table_z0 - 0.6]) cylinder(d = table_d, h = table_t + 0.6, $fn = 180);
    translate([0, 0, table_z0 - 1]) cylinder(r = ins_r + 4.7, h = 1);     // 0.6 deep centring recess: sits on the hub top
    for (a = [45 : 90 : 359]) rotate(a) translate([ins_r, 0, table_z0 - 1]) {
        cylinder(d = 3.4, h = table_t + 2, $fn = 24);
        translate([0, 0, table_t + 1 - 3.2]) cylinder(d = 6.0, h = 4, $fn = 24);   // M3 SHCS head, 3 deep
    }
}

module spacer() translate([0, 0, brg1_z + brg_w]) difference() {
    cylinder(d = nub_d, h = spacer_l);
    translate([0, 0, -1]) cylinder(d = brg_id + 0.3, h = spacer_l + 2);
}

module ghosts() {
    %translate([-motor_s / 2, motor_y - motor_s / 2, motor_clear]) cube([motor_s, motor_s, motor_len]);
    %translate([0, motor_y, deck_z0]) cylinder(r = small_pr, h = pulley_tc + belt_w / 2);
    %translate([0, 0, belt_z - belt_w / 2]) linear_extrude(belt_w) difference() {
        hull() { circle(r = big_pr + 0.6); translate([0, motor_y]) circle(r = small_pr + 0.6); }
        hull() { circle(r = big_pr - 0.4); translate([0, motor_y]) circle(r = small_pr - 0.4); }
    }
    %for (z = [brg1_z, brg2_z]) translate([0, 0, z]) difference() { cylinder(d = brg_od, h = brg_w); cylinder(d = brg_id, h = 3 * brg_w, center = true); }
    %translate([btn_off - sw_l / 2, sw_y - sw_h, cam_z0 + cam_h / 2 - sw_t / 2]) cube([sw_l, sw_h, sw_t]);
}

if (part == "assembly") { color("SteelBlue") base(); color("Orange") hub(); color("Silver", 0.6) table(); spacer(); ghosts(); }
if (part == "section") difference() {
    union() { color("SteelBlue") base(); color("Orange") hub(); color("Silver") table(); spacer(); }
    translate([0, -200, -1]) cube([400, 400, 200]);
}
if (part == "base") base();
if (part == "hub") translate([0, 0, -hub_z0]) hub();
if (part == "table") rotate([180, 0, 0]) translate([0, 0, -table_z1]) table();   // print face down
if (part == "spacer") translate([0, 0, -(brg1_z + brg_w)]) spacer();
