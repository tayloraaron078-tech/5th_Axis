// tilt_b2.scad - tilt (B) axis redesign, DRAFT 1 (2026-12-17). NOT printed or test-fitted.
// Replaces tilt_pivot.scad's bracket + rotor + cradle (that file stays as the record of what is on
// the printer now). Goal: remove the ~0.5 mm step at B ~45 (slack that flips sides with the load)
// and cut the number of joints.
//
// What changed (see HQ STATUS "Tilt (B) redesign"):
//   - Metal 80T GT2 pulley (8 mm bore) on a hardened 8 mm D-shaft. 20T -> 80T = 4:1, so
//     [manual_stepper tilt] rotation_distance: 90 (real teeth, the belt seats; no more 91.67 fudge).
//   - The shaft turns in TWO 608 bearings 26 mm apart, both in ONE printed bracket (rear bearing in
//     the back plate, front bearing in a front arm; a bridge between the belt strands joins them).
//     Printed back face down, both bores are cut in the same layers' XY -> coaxial.
//   - ONE printed cradle clamps the shaft (D-bore + 2 set screws on the flat, square nuts). No
//     rotor, no heat-sets in the drive path. Its back face sits on 8x12 shims on the front inner race.
//   - Bias: a constant-force spring pulls a cord wrapped in a groove round the cradle disc, so the
//     drive is always loaded the same way across the whole tilt range (constant torque).
//   - Filament path: the 4.25 PTFE bore runs down to a shoulder 1.2 above the X1E tab; below it a cone
//     3.0 -> 2.2 lands on the 2 mm inlet. Use a pass-through M10 fitting (tube to the shoulder) or
//     a PTFE spacer under a stop-type fitting. The hotend tab sits between two locating lips.
//   - ADXL345 carrier (2 x M3 into the blower block top; the board's own M6 screw holds it) + a wiring tie-bar.
//   - The blower block, duct mount and nozzle keep the same layout relative to the nozzle, so the
//     printed duct (and the probe dock on its wing) still fit. The nozzle moves 0.7 mm forward and,
//     with the 260 loop, the pivot sits 2.4 mm higher on the plate.
// DRAFT 2 (2026-12-17): tilt switch on a pad of the front arm (2 x M2 into the bracket), flag lug molded
// on the cradle (same place as the old flag: the probe passes under it), hard stop = a tooth on the
// cradle against an M3 stop screw in a boss on the bracket. Probe + dock checked as they ride with the
// duct. Still open: head_model.json update, spring choice.
// 2026-12-19: real 80T and ADXL345 V2.0 sizes (owner's parts.STEP). The 80T flanges are 2.0 thick, not 1.2:
// the back plate gets a relief pocket behind the pulley, and everything in front of it moves 0.8 forward.
//
// ASSUMED (measure before printing): constant-force spring coil 16 dia x 8 wide.
//
// Coordinates as tilt_pivot.scad: origin = motor shaft centre on the plate's FRONT face, X right,
// Z up (seen from the front), d = depth in front of the plate face (world Y = -d).

part = "assembly";   // [assembly, bracket, cradle, sled, spool, check, check_button, check_probe, check_sled, check_board, check_screws]
B = 0;               // preview tilt (deg); + = nozzle swings toward +X

/* [Plate and motor] (unchanged, from plate.STEP) */
plate_t = 3.15;
plate_bottom_z = -69; plate_top_z = 21; plate_right_x = 21;
plate_holes = [[-20.5, -29.5], [-14, -37], [-36, -34.55], [-36, -64.3]];
bump_holes  = [[-2.01, -47.01], [12.01, -47.01]];
// The plate hole at [-14, -37] is NOT used: the front arm covers it, and a driver channel there would cut the
// tilt switch's outer M2 hole. [-20.5, -29.5] is 10 mm away.
used_holes = [plate_holes[0], plate_holes[2], plate_holes[3]];
bump_r = 3; bump_h = 3.55;
belt_d = 14.5;        // belt plane, fixed by the motor's 20T (tooth centre 17.65 from the motor face)
shaft_out = 20;

/* [Belt] */
belt_loop = 260;      // closed 2GT-6 loop on hand. 264 would keep the pivot 80 below the motor.
pivot_drop = 77.65;   // motor shaft -> pivot at mid-slot (solved for the 260 loop below)
slot_travel = 4;
motor_pitch_r = 20 * 2 / (2 * PI);
pul_teeth = 80;

/* [80T pulley] (real part, from the owner's parts.STEP 2026-12-19: 18 long overall, bore 8) */
pul_fl_d = 55;        // flange diameter
pul_tooth_w = 7;      // between the flanges
pul_fl_t = 2;
pul_teeth_od = 50.4;  // outside of the teeth
pul_gap = 0.6;        // pulley back face to the floor of its relief pocket in the back plate
pul_pocket_c = 1;     // pocket radius beyond the flange
pul_hub_d = 30; pul_hub_l = 7;   // hub faces FORWARD (toward the cradle)

/* [Shaft and bearings] */
brg_od = 22; brg_w = 7; brg_fit = 0.15;   // 608-2RS
shim_t = 1;           // 8 x 12 x 1 shim: pulley hub -> front bearing inner race only
shim2_t = 1.5;        // 8 x 12 shims (1 + 0.5): front inner race -> cradle back face
shaft_d = 8; dflat = 0.5;   // D-shaft (or ground flat), flat on TOP at B = 0

/* [Bracket] */
bracket_t = 9;        // back plate
hole_r_pad = 6; boss_r = 15;
bump_clear = 0.4;
m3_clear = 3.4; head_cb = 3.3;         // plate holes: M3 x 8 socket head
bump_cb = 2.3;        // bump holes: M3 x 8 BUTTON head (1.65 high), sunk so the pulley flange clears it
acc_d = 6.4;          // driver channels to the bump screws, through the bridge and the front arm
jack_x = 13.3; jack_dd = 2.5;          // M3 x 10 set screw (1.5 mm key) as the jack, under the bump
jack_pilot = 2.5; jack_thread = 7; jack_key = 2.4;
jack_exit_z = -86;
arm_t = 8;            // front arm: bearing 7 + 1.0 front lip
lip_hole = 15;        // front lip bore (clears the cradle nub, holds the outer race)
bridge_z = [-48, -25]; bridge_hw = [15, 9];   // bridge column between the belt strands (world z)
strand_clear = 3;

/* [Bias spring] (constant force) */
bias_side = 1;        // +1: cord leaves the disc on the right going up (pulls toward +B). -1: mirror
cord_r = 18.5;        // groove bottom radius on the cradle disc
groove_arc = [252, 480];   // cradle-frame angles the cord can touch (exit up to -B_stop + 20; clear of lug + tooth)
B_max = 90;           // highest tilt in use (tilt_panel max_b); the cord stays wrapped up to here
anchor_a = 256;       // cord anchor (cradle frame): radial hole -> axial hole -> knot pocket in the back face
spool_d = 16; spool_w = 8; spool_up = 62;   // spool centre height above the pivot
spool_axle = 3.4;     // M3 axle screw

/* [Tilt switch + flag + hard stop] (switch = the Q5 button switch, as tilt_switch.scad) */
B_trip = -95;         // switch trips here (homing runs negative)
phi_s = 120;          // switch radial line (front view) at the trip
sw_l = 19.85; sw_h = 10.5; sw_t = 6.4; btn_up = 4.0; btn_d = 3.4; btn_off = 2.2;
hole_pitch_sw = 9.5; hole_z_sw = 2.85; m2_pilot = 1.8; term_h = 10;
r_sw_in = 25.5;       // switch inner end from the pivot
h_trip = 3.5;         // lug face above the switch top face at the trip
lug_r = 36; lug_w = 8; lug_r0 = 12;    // flag lug (same reach as the old flag: probe passes under it)
B_stop = -97.5;       // hard stop
phi_stop = 80;        // stop screw radial line at B_stop
tooth_r = 24.5; tooth_w = 4;           // stop tooth (stays inside r_sw_in, so it passes under the switch)
stop_x = [20.5, 27.5]; stop_len = 9;   // stop boss in the stop frame (x radial, back from the tooth face)
stop_screw_r = 23;

/* [Cradle] */
disc_r = 19.5; disc_t = 6;
groove_w = 2.4;       // cord groove (V, 45 deg flanks print without support)
setscrew_d = [1.5, 5.0];   // set screw positions along the bore, from the cradle back face
nut_w = 5.6; nut_t = 2.0;  // M3 square nut pocket

/* [X1E hotend] (measured, as tilt_pivot.scad) */
tab_len = 12; tab_th = 7.5; tab_h = 7;
hole_pitch = 7; hole1_from_end = 2.5; noz_from_end = 6; hole_up = 0;
tab_off = 1.75; tab_top_to_tip = 44.65; tab_screw_pilot = 2.6; tab_pilot_len = 6.5;
heatsink_w = 25; heatsink_d = 16; heatsink_h = 18.5;
fan_s = 25.3; fan_t = 10;
sock_x = 13.8; sock_y = 14.8; sock_h = 19.5; tip_out = 2.5;
tab_z = 0; hs_clear = 0.5;
lip_len = 3; lip_t = 2; lip_clear = 0.15;   // tab locating lips

/* [Bowden holder + funnel] */
ptfe_bore = 4.25; m10_pilot = 9.2; m10_depth = 7;
holder_r = 8.5; holder_gap = 0.2;
seat_h = 1.2;         // shoulder height above the holder underside (the tube stops here)
cone_top = 3.0; cone_bot = 2.2;

/* [Blower block] (same as tilt_pivot.scad, relative to the nozzle) */
blower_s = 40; blower_t = 20; blower_hole = 3.5; blower_hole_in = 2.5;
outlet_w = 26.5; outlet_t = 17.5; outlet_from_edge = 1.3;
blower_bottom = -21; duct_plate_t = 3; blower_gap = 0.5;
blk_z0 = 8; blk_top_pad = 4.5; blk_side_pad = 4.5;
coupling_r = 7; coupling_gap = 1;
insert_d = 4.0; insert_depth = 6; insert_lead_d = 4.5; insert_lead_h = 1;

/* [ADXL345 carrier] (BTT ADXL345 V2.0, from the owner's parts.STEP 2026-12-19) */
adxl_l = 33.6; adxl_w = 15.6; adxl_t = 1.6;   // PCB (35.0 long with the USB port, 5.1 thick overall)
adxl_usb_out = 1.4; adxl_usb_w = 9; adxl_usb_l = 7.5; adxl_h = 5.1;   // USB port: overhang, width, length, top
adxl_m6_usb = 13.15;  // M6 hole centre from the PCB's USB end (6.3 hole, centred across the width)
adxl_btn_z = 1.75;    // a side button sticks 1.5 out of one long edge, this far above the PCB's underside
adxl_usb = -1;        // USB port toward -X (the tie-bar side) or +1
wash_d = 13.1; wash_t = 2.2; m6_len = 8;      // silicone washer (6.05 bore), M6 x 8 socket head
// ONE washer, under the screw head: the board sits hard on the carrier so it feels the real vibration,
// and 4.2 mm of screw is left for the plastic (with both washers only 2.0).
m6_pilot = 5.3;       // the M6 cuts its own thread
sled_t = 6;           // carrier thickness
sled_x = [-2.55, 13.45];      // 2 x M3 x 12 into the block top, clear of the blower inserts
sled_cb = 3.3; sled_pilot = 2.6; sled_pilot_l = 10.5;   // the screws reach 9.3 in
adxl_lip = 1.2; adxl_lip_h = 1.4; adxl_c = 0.2;   // lips along both long edges stop the board turning

$fn = 64;

// ---------------------------------------------------------------- derived
pivot_z = -pivot_drop;
pul_pitch_r = pul_teeth * 2 / (2 * PI);
ratio = pul_teeth / 20;
function loop_len(C) = let(a = asin((pul_pitch_r - motor_pitch_r) / C))
    2 * C * cos(a) + (PI + 2 * a * PI / 180) * pul_pitch_r + (PI - 2 * a * PI / 180) * motor_pitch_r;
tan_a = asin((pul_pitch_r - motor_pitch_r) / pivot_drop);
// strand x at world height z (right strand; left is mirrored)
st_x0 = motor_pitch_r * cos(tan_a); st_z0 = motor_pitch_r * sin(tan_a);
st_x1 = pul_pitch_r * cos(tan_a);   st_z1 = pivot_z + pul_pitch_r * sin(tan_a);
function strand_x(z) = st_x0 + (st_x1 - st_x0) * (st_z0 - z) / (st_z0 - st_z1);

pul_d0 = belt_d - pul_tooth_w / 2 - pul_fl_t;       // pulley back face
pul_d1 = belt_d + pul_tooth_w / 2 + pul_fl_t;       // front flange face
hub_d1 = pul_d1 + pul_hub_l;                         // hub front face
brg1_d0 = bracket_t - brg_w - 0.5;                   // rear bearing (seated from the front)
arm_d0 = hub_d1 + shim_t - 0.2;                      // front arm back face (bearing sits 0.2 proud)
pul_pocket_d = min(bracket_t, pul_d0 - pul_gap);     // pocket floor
brg2_d0 = hub_d1 + shim_t;                           // front bearing back face
brg2_d1 = brg2_d0 + brg_w;
arm_d1 = arm_d0 + arm_t;
cradle_d0 = brg2_d1 + shim2_t;                       // cradle back face, on the shims (0.5 clear of the arm)
cradle_d1 = cradle_d0 + disc_t;
shaft_d0 = brg1_d0; shaft_d1 = cradle_d1 - 0.5;

hs_r = max(heatsink_w, fan_s) / 2;
noz_d = cradle_d1 + hs_clear + hs_r - tab_off;
hs_d = noz_d + tab_off;
tab_d0 = noz_d - tab_th / 2; tab_d1 = tab_d0 + tab_th;
tab_x0 = -noz_from_end;
tab_top = tab_z - hole_up + tab_h / 2;
tip_z = tab_top - tab_top_to_tip;
holder_z0 = tab_top + holder_gap;

plate_d0 = hs_d + hs_r + blower_gap;
blower_d0 = plate_d0 + duct_plate_t;
blower_x0 = -(outlet_from_edge + outlet_w / 2);
blower_top = blower_bottom + blower_s;
blower_ears = [[blower_x0 + blower_hole_in, blower_top - blower_hole_in],
               [blower_x0 + blower_s - blower_hole_in, blower_top - blower_hole_in],
               [blower_x0 + blower_s - blower_hole_in, blower_bottom + blower_hole_in]];
arm_end = [blower_ears[0], blower_ears[1]];
blk_d0 = noz_d + coupling_r + coupling_gap;
blk_x0 = arm_end[0][0] - blk_side_pad; blk_x1 = arm_end[1][0] + blk_side_pad;
blk_z1 = arm_end[0][1] + blk_top_pad;
holder_z1 = max(holder_z0 + seat_h + m10_depth + 2, blk_z1);

pocket_bot = bump_holes[0][1] - bump_r - slot_travel / 2 - bump_clear;
jack_tz = pocket_bot - jack_thread;
spool_x = bias_side * (cord_r + spool_d / 2);       // tape leaves the spool's inner side at x = +-cord_r
cord_d = cradle_d0 + disc_t / 2;                     // cord / spool plane

// ---------------------------------------------------------------- report
echo(str("Reduction ", ratio, ":1 -> rotation_distance: ", 360 / ratio));
echo(str("Arm (pivot -> tip) ", -tip_z, "; nozzle ", noz_d, " in front of the plate (was 52.4); pivot ",
         pivot_drop, " below the motor shaft (was 80)"));
echo(str("Belt ", belt_loop, " loop: needs ", loop_len(pivot_drop - slot_travel / 2), " (slot top) / ",
         loop_len(pivot_drop), " (mid) / ", loop_len(pivot_drop + slot_travel / 2), " (slot bottom)"));
echo(str("Stack (d): bracket 0-", bracket_t, ", rear bearing ", brg1_d0, "-", brg1_d0 + brg_w, ", pulley ",
         pul_d0, "-", hub_d1, ", shim, front bearing ", brg2_d0, "-", brg2_d1, ", arm ", arm_d0, "-", arm_d1,
         ", cradle ", cradle_d0, "-", cradle_d1, "; bearing span (centres) ", brg2_d0 - brg1_d0));
echo(str("Shaft: 8 mm D-shaft, ", ceil(shaft_d1 - shaft_d0), " mm long (d ", shaft_d0, " to ", shaft_d1, ")"));
echo(str("Cord travel over B -95..+100: ", cord_r * PI * 195 / 180, " mm (constant-force spring: torque ",
         "= F x ", cord_r, " mm at every angle)"));

// ---------------------------------------------------------------- checks
assert(abs(loop_len(pivot_drop) - belt_loop) < 0.3, "pivot_drop does not fit the belt loop at mid-slot");
assert(brg1_d0 + brg_w - pul_pocket_d <= 0.5, "Pulley pocket leaves too little of the rear bearing seat");
assert(pul_d0 >= bracket_t - bump_cb + 1.65 + 0.5, "Pulley flange rubs the bump screw heads");
assert(pul_d0 >= brg1_d0 + brg_w + 0.4, "Pulley rubs the rear bearing");
for (p = used_holes) assert(norm([p[0], p[1] - slot_travel / 2 - pivot_z]) - 3.1 >= pul_fl_d / 2 + pul_pocket_c, "Pulley pocket reaches a screw head");
assert(m6_len - wash_t - adxl_t >= 4 && m6_len - wash_t - adxl_t <= sled_t - 0.5, "M6 grip in the carrier");
for (x = sled_x, e = arm_end) assert(abs(x - e[0]) >= insert_lead_d / 2 + sled_pilot / 2 + 2, "Carrier screw hits a blower insert");
assert(belt_d + 4.5 <= shaft_out + 0.5, "Motor pulley off the end of the motor shaft");
assert(bridge_z[0] - pivot_z >= pul_fl_d / 2 + 2, "Bridge too close to the pulley flange");
assert(strand_x(bridge_z[0]) - bridge_hw[0] >= strand_clear, "Bridge bottom too close to the belt strands");
assert(strand_x(bridge_z[1]) - bridge_hw[1] >= strand_clear, "Bridge top too close to the belt strands");
assert(abs(jack_x - (bump_holes[0][0] + bump_holes[1][0]) / 2) <= (bump_holes[1][0] - bump_holes[0][0]) / 2 + bump_r - 1.5,
       "Jack screw is not under the bump");
assert(jack_x - jack_key / 2 - (brg_od + brg_fit) / 2 >= 1.0, "Jack key channel cuts into the rear bearing seat");
assert(hs_d - hs_r >= cradle_d1 + 0.4, "Heatsink hits the cradle disc");
assert(tab_d0 - tab_pilot_len >= shaft_d1 + 0.5, "Tab screw pilots reach the shaft");
assert(sqrt(spool_x * spool_x + spool_up * spool_up) - spool_d / 2 > 45, "Spool inside the cradle's sweep");
assert(lug_r >= r_sw_in + sw_l / 2 - btn_off + btn_d / 2 + 1, "Lug too short to cover the button");
assert(tooth_r <= r_sw_in - 0.8, "Stop tooth would hit the switch's inner end");
assert(stop_screw_r - 1.25 >= stop_x[0] + 0.8 && stop_screw_r + 1.25 <= stop_x[1] - 0.8, "Stop screw breaks out of its boss");
assert(stop_x[0] >= disc_r + 0.8, "Stop boss rubs the cradle disc");
lug_edge = phi_s - B_trip + atan((h_trip + lug_w) / cord_r);   // lug's far edge at the groove bottom
assert(groove_arc[0] - lug_edge >= 3, "Cord groove runs into the flag lug");
assert(groove_arc[1] - 360 >= -B_stop + 18, "Cord groove ends before the cord leaves the disc");
assert(anchor_a > groove_arc[0] + 2 && anchor_a < 360 - B_max - 5, "Cord anchor outside the groove, or the cord unwraps before B_max");
assert(phi_stop - B_stop + atan(tooth_w / tooth_r) < groove_arc[0] - 360 + 360 && phi_stop - B_stop > groove_arc[1] - 360 + 5, "Stop tooth sits in the cord groove");

// ---------------------------------------------------------------- helpers
module dslab(d0, d1) translate([0, -d0, 0]) rotate([90, 0, 0]) linear_extrude(d1 - d0) children();
module dcyl(dia, d0, d1, x = 0, z = 0, fn = 0)
    translate([x, -d0, z]) rotate([90, 0, 0]) cylinder(d = dia, h = d1 - d0, $fn = fn > 0 ? fn : $fn);
module vslot(p, d) hull() for (o = [-1, 1]) translate([p[0], p[1] + o * slot_travel / 2]) circle(d = d);
module dshape(dia, flat) intersection() { circle(d = dia); translate([-dia, -dia]) square([2 * dia, 1.5 * dia - flat]); }

function pol(r, a) = [r * cos(a), r * sin(a)];
module sector2d(r0, r1, a0, a1) {
    n = max(2, ceil((a1 - a0) / 2));
    polygon(concat([for (i = [0 : n]) pol(r1, a0 + (a1 - a0) * i / n)],
                   [for (i = [n : -1 : 0]) pol(r0, a0 + (a1 - a0) * i / n)]));
}
// 2D frames in pivot coordinates: x radial, +y counter-clockwise (the lug arrives moving -y)
module sw2d() translate([r_sw_in, -sw_h]) square([sw_l, sw_h]);
sw_mid = r_sw_in + sw_l / 2;
btn_x = sw_mid - btn_off;
sw_holes = [for (o = [-1, 1]) [sw_mid + o * hole_pitch_sw / 2, -sw_h + hole_z_sw]];

// ---------------------------------------------------------------- BRACKET (fixed, one piece)
module back2d() hull() {
    for (p = concat(plate_holes, bump_holes)) translate(p) circle(r = hole_r_pad);
    translate([0, pivot_z]) circle(r = boss_r);
    for (z = [jack_tz, jack_exit_z + 3]) translate([jack_x, z]) circle(r = jack_key / 2 + 2.5);
}
module bridge2d() polygon([[-bridge_hw[0], bridge_z[0]], [bridge_hw[0], bridge_z[0]],
                           [bridge_hw[1], bridge_z[1]], [-bridge_hw[1], bridge_z[1]]]);
module arm2d() {
    hull() { translate([0, pivot_z]) circle(r = boss_r); bridge2d(); }
    // spring post: up the bias side to the spool
    hull() {
        translate([bias_side * (bridge_hw[1] - 1), bridge_z[1] - 8]) square([2, 8], center = true);
        translate([spool_x, pivot_z + spool_up]) circle(d = spool_d + 4);
    }
}
module bracket() difference() {
    union() {
        dslab(0, bracket_t) back2d();
        dslab(bracket_t - 0.01, arm_d0 + 0.01) bridge2d();
        dslab(arm_d0, arm_d1) arm2d();
        // switch pad (the switch screws flat onto its front face) joined to the pivot boss
        dslab(arm_d0, arm_d1) translate([0, pivot_z]) hull() { circle(r = boss_r); rotate(phi_s) offset(r = 2) sw2d(); }
        // stop boss, out to the cradle's plane
        dslab(arm_d0, cradle_d1 - 0.1) translate([0, pivot_z]) rotate(phi_stop)
            translate([stop_x[0], -stop_len]) square([stop_x[1] - stop_x[0], stop_len - 0.6]);
        // spool axle boss, to the cord plane
        dcyl(spool_d * 0.6, arm_d1 - 0.01, cord_d - spool_w / 2 - 0.3, spool_x, pivot_z + spool_up);
    }
    for (p = concat(used_holes, bump_holes)) dslab(-1, bracket_t + 1) vslot(p, m3_clear);
    // bump screws: driver channels from the front; the right one runs out through the bridge's edge
    for (p = bump_holes) dslab(bracket_t - bump_cb, arm_d1 + 1) vslot(p, acc_d);
    dslab(bracket_t + 0.01, arm_d1 + 1) hull() for (x = [0, 6]) translate([x, 0]) vslot(bump_holes[1], acc_d);
    for (p = used_holes) dslab(bracket_t - head_cb, bracket_t + 1) vslot(p, 6.2);   // heads under the belt
    // jack: M3 set screw threaded up under the bump, 1.5 mm key from below
    translate([jack_x, -jack_dd, jack_tz - 1]) cylinder(d = jack_pilot, h = jack_thread + 2);
    translate([jack_x, -jack_dd, jack_exit_z - 20]) cylinder(d = jack_key, h = jack_tz - jack_exit_z + 20);
    dslab(-1, bump_h + bump_clear) offset(r = bump_clear) hull() for (p = bump_holes) vslot(p, 2 * bump_r);
    // rear bearing: seat from the front, 1.5 mm shoulder at the back
    dcyl(brg_od + brg_fit, brg1_d0, bracket_t + 1, 0, pivot_z);
    dcyl(lip_hole, -1, brg1_d0 + 0.01, 0, pivot_z);
    // relief behind the pulley's back flange
    dslab(pul_pocket_d, bracket_t + 0.01) translate([0, pivot_z]) circle(r = pul_fl_d / 2 + pul_pocket_c);
    // front bearing: seat from the back, lip at the front
    dcyl(brg_od + brg_fit, arm_d0 - 1, brg2_d1, 0, pivot_z);
    dcyl(lip_hole, brg2_d1 - 0.01, arm_d1 + 1, 0, pivot_z);
    // switch: 2 x M2 self-tapping into the pad
    dslab(arm_d1 - 6, arm_d1 + 0.01) translate([0, pivot_z]) rotate(phi_s) for (h = sw_holes) translate(h) circle(d = m2_pilot, $fn = 16);
    // stop screw: M3 self-taps into the boss along the tooth's path; tip set at the tooth face
    translate([0, 0, pivot_z]) rotate([0, -phi_stop, 0]) translate([stop_screw_r, -cord_d, -stop_len - 1])
        cylinder(d = 2.5, h = stop_len + 2, $fn = 16);
    // spool axle (M3 self-taps from the front)
    dcyl(2.6, arm_d0 + 2, cord_d + 5, spool_x, pivot_z + spool_up);
}

// ---------------------------------------------------------------- CRADLE (turns, one piece; pivot coords)
module cradle() difference() {
    union() {
        dcyl(2 * disc_r, cradle_d0, cradle_d1);
        // flag lug: leading face h_trip above the switch top face at B_trip
        dslab(cradle_d0, cradle_d1) rotate(phi_s - B_trip) translate([lug_r0, h_trip]) square([lug_r - lug_r0, lug_w]);
        // stop tooth: its face meets the stop screw tip at B_stop
        dslab(cradle_d0, cradle_d1) rotate(phi_stop - B_stop) translate([lug_r0, 0]) square([tooth_r - lug_r0, tooth_w]);
        // tab block + locating lips
        dslab(cradle_d1 - 0.01, tab_d0)
            translate([tab_x0 - lip_t - lip_clear, tab_z - hole_up - tab_h / 2 - 1])
                square([tab_len + 2 * (lip_t + lip_clear), tab_h + 2]);
        for (s = [-1, 1]) dslab(tab_d0 - 0.01, tab_d0 + lip_len)
            translate([s < 0 ? tab_x0 - lip_t - lip_clear : tab_x0 + tab_len + lip_clear, tab_z - hole_up - tab_h / 2])
                square([lip_t, tab_h]);
        // Bowden holder, bridged back to the disc and forward to the blower block
        hull() {
            translate([0, -noz_d, holder_z0]) cylinder(r = holder_r, h = holder_z1 - holder_z0);
            translate([-holder_r, -(cradle_d1 + 1), holder_z0]) cube([2 * holder_r, 1.01, holder_z1 - holder_z0]);
        }
        hull() {
            translate([0, -noz_d, holder_z0]) cylinder(r = holder_r, h = holder_z1 - holder_z0);
            translate([-holder_r, -plate_d0, holder_z0]) cube([2 * holder_r, 1, holder_z1 - holder_z0]);
        }
        translate([blk_x0, -plate_d0, blk_z0]) cube([blk_x1 - blk_x0, plate_d0 - blk_d0, blk_z1 - blk_z0]);
        for (s = [-1, 1]) let(xe = s < 0 ? blk_x0 : blk_x1, run = abs(xe) - holder_r) hull() {
            translate([min(xe, s * holder_r), -plate_d0, blk_z0]) cube([abs(xe - s * holder_r), plate_d0 - blk_d0, blk_z1 - blk_z0]);
            translate([s * holder_r - (s < 0 ? 0.01 : 0), -blk_d0, blk_z0])
                cube([0.01, min(run, blk_d0 - cradle_d1 + 0.01), blk_z1 - blk_z0]);
        }
        // wiring tie-bar on the holder's left side
        translate([-holder_r - 6, -(noz_d + 3), holder_z1 - 8]) difference() {
            cube([7, 6, 8]);
            translate([1.5, -1, 2.5]) cube([2.2, 8, 3.5]);
        }
    }
    // D-bore + 2 set screws on the flat (square nuts from the side)
    translate([0, -(cradle_d0 - 1), 0]) rotate([90, 0, 0]) linear_extrude(disc_t + 2)
        dshape(shaft_d + 0.15, dflat);
    for (sd = setscrew_d) {
        translate([0, -(cradle_d0 + sd), 0]) cylinder(d = 3.3, h = disc_r + 1);
        translate([-nut_w / 2, -(cradle_d0 + sd + nut_t / 2 + 0.15), shaft_d / 2 + 1]) cube([disc_r + 1, nut_t + 0.3, nut_w + 0.3]);
    }
    // cord groove, only where the cord can lie; anchor: radial hole, axial hole, knot pocket at the back
    dslab(cord_d - groove_w / 2, cord_d + groove_w / 2) sector2d(cord_r, disc_r + 1, groove_arc[0], groove_arc[1]);
    rotate([0, -anchor_a, 0]) translate([cord_r - 4.8, -cord_d, 0]) rotate([0, 90, 0]) cylinder(d = 1.6, h = 6, $fn = 12);
    dcyl(1.6, cradle_d0 - 1, cord_d + 0.8, (cord_r - 4) * cos(anchor_a), (cord_r - 4) * sin(anchor_a), 12);
    dcyl(4, cradle_d0 - 1, cradle_d0 + 2.5, (cord_r - 4) * cos(anchor_a), (cord_r - 4) * sin(anchor_a), 24);
    // tab screws (M3 self-tappers)
    for (i = [0, 1]) dcyl(tab_screw_pilot, tab_d0 - tab_pilot_len, tab_d0 + 1, tab_x0 + hole1_from_end + i * hole_pitch, tab_z);
    // filament path: PTFE bore to the seat, cone to the inlet, M10 thread at the top
    translate([0, -noz_d, holder_z0 + seat_h]) cylinder(d = ptfe_bore, h = holder_z1 - holder_z0);
    translate([0, -noz_d, holder_z0 - 0.01]) cylinder(d1 = cone_bot, d2 = cone_top, h = seat_h + 0.02);
    translate([0, -noz_d, holder_z1 - m10_depth]) cylinder(d = m10_pilot, h = m10_depth + 1);
    // blower inserts (as now)
    for (p = arm_end) {
        dcyl(insert_d, plate_d0 - insert_depth, plate_d0 + 1, p[0], p[1]);
        dcyl(insert_lead_d, plate_d0 - insert_lead_h, plate_d0 + 1, p[0], p[1]);
    }
    // ADXL carrier: 2 x M3 self-tap into the block top
    for (x = sled_x) translate([x, -sled_d, blk_z1 - sled_pilot_l]) cylinder(d = sled_pilot, h = sled_pilot_l + 1, $fn = 24);
}

// ---------------------------------------------------------------- SLED (ADXL345 carrier, screws onto the block top)
sled_d = (blk_d0 + plate_d0) / 2;                    // screw line, centre of the block's depth
adxl_d0 = sled_d + 3.1 + 0.2 + adxl_lip + adxl_c;    // board's back edge, clear of the M3 heads
adxl_d = adxl_d0 + adxl_w / 2;                       // board centre line
adxl_x0 = (blk_x0 + blk_x1 - adxl_l) / 2;            // PCB left end
adxl_m6_x = adxl_usb < 0 ? adxl_x0 + adxl_m6_usb : adxl_x0 + adxl_l - adxl_m6_usb;
adxl_z = blk_z1 + sled_t;                            // PCB underside
module sled() difference() {
    // 1 mm short of the PCB at both ends, so the USB plug's body clears it
    union() {
        translate([adxl_x0 + 1, -(adxl_d0 + adxl_w + adxl_c + adxl_lip), blk_z1])
            cube([adxl_l - 2, adxl_d0 + adxl_w + adxl_c + adxl_lip - blk_d0, sled_t]);
        for (d = [adxl_d0 - adxl_c - adxl_lip, adxl_d0 + adxl_w + adxl_c])
            translate([adxl_x0 + 1, -(d + adxl_lip), adxl_z - 0.01]) cube([adxl_l - 2, adxl_lip, adxl_lip_h + 0.01]);
    }
    for (x = sled_x) translate([x, -sled_d, blk_z1 - 1]) {
        cylinder(d = 3.4, h = sled_t + 2);
        translate([0, 0, 1 + sled_t - sled_cb]) cylinder(d = 6.2, h = sled_cb + 1);
    }
    translate([adxl_m6_x, -adxl_d, blk_z1 - 1]) cylinder(d = m6_pilot, h = sled_t + 2);
    translate([adxl_m6_x, -adxl_d, adxl_z - 0.6]) cylinder(d1 = m6_pilot, d2 = 6.5, h = 0.61);
}
module adxl_ghost(plug = false) translate([adxl_x0, -(adxl_d + adxl_w / 2), adxl_z]) {
    ux = adxl_usb < 0 ? -adxl_usb_out : adxl_l + adxl_usb_out - adxl_usb_l;
    difference() {
        union() {
            cube([adxl_l, adxl_w, adxl_t]);
            // the port is 1 mm off centre in the STEP
            translate([ux, (adxl_w - adxl_usb_w) / 2 + (adxl_usb < 0 ? 1 : -1), adxl_t]) cube([adxl_usb_l, adxl_usb_w, adxl_h - adxl_t]);
        }
        translate([adxl_m6_x - adxl_x0, adxl_w / 2, -1]) cylinder(d = 6.3, h = 4);
    }
    translate([adxl_m6_x - adxl_x0, adxl_w / 2, adxl_t]) {
        cylinder(d = wash_d, h = wash_t);
        translate([0, 0, wash_t]) cylinder(d = 10, h = 6);
    }
    // USB-C plug body, 12.5 x 7 x 25 (typical, not measured)
    if (plug) translate([adxl_usb < 0 ? ux - 25 : ux + adxl_usb_l, adxl_w / 2 - 6.25 + (adxl_usb < 0 ? 1 : -1), 3.35 - 3.5]) cube([25, 12.5, 7]);
}

// ---------------------------------------------------------------- SPOOL (constant-force spring drum)
module spool() difference() {
    union() { cylinder(d = spool_d - 1, h = spool_w); cylinder(d = spool_d + 3, h = 1); translate([0, 0, spool_w - 1]) cylinder(d = spool_d + 3, h = 1); }
    translate([0, 0, -1]) cylinder(d = spool_axle, h = spool_w + 2);
}

// ---------------------------------------------------------------- ghosts
module pulley80_ghost() {
    dcyl(pul_fl_d, pul_d0, pul_d0 + pul_fl_t, 0, pivot_z);
    dcyl(pul_teeth_od, pul_d0 + pul_fl_t, pul_d1 - pul_fl_t, 0, pivot_z);
    dcyl(pul_fl_d, pul_d1 - pul_fl_t, pul_d1, 0, pivot_z);
    dcyl(pul_hub_d, pul_d1, hub_d1, 0, pivot_z);
}
module shaft_ghost() translate([0, -shaft_d0, pivot_z]) rotate([90, 0, 0]) linear_extrude(shaft_d1 - shaft_d0) dshape(shaft_d, dflat);
module bearings_ghost() { dcyl(brg_od, brg1_d0, brg1_d0 + brg_w, 0, pivot_z); dcyl(brg_od, brg2_d0, brg2_d1, 0, pivot_z); }
module belt_ghost() {
    for (s = [-1, 1]) dslab(belt_d - 3, belt_d + 3) hull() {
        translate([s * st_x0, st_z0]) circle(d = 1.4);
        translate([s * st_x1, st_z1]) circle(d = 1.4);
    }
    dcyl(2 * motor_pitch_r, belt_d - 3, belt_d + 3);
}
module spring_ghost() {
    translate([spool_x, -(cord_d - spool_w / 2), pivot_z + spool_up]) rotate([90, 0, 0]) cylinder(d = spool_d, h = spool_w);
    color("Red") translate([bias_side * cord_r, -cord_d, pivot_z]) cylinder(d = 1, h = spool_up);   // tape / cord
}
module x1e_ghost() {
    tb = tab_z - hole_up - tab_h / 2;
    translate([tab_x0, -tab_d1, tb]) cube([tab_len, tab_th, tab_h]);
    translate([-heatsink_d / 2, -(hs_d + heatsink_w / 2), tb - heatsink_h]) cube([heatsink_d, heatsink_w, heatsink_h]);
    translate([heatsink_d / 2, -(hs_d + fan_s / 2), tb - fan_s]) cube([fan_t, fan_s, fan_s]);
    translate([-sock_x / 2, -(noz_d + sock_y / 2), tip_z + tip_out]) cube([sock_x, sock_y, sock_h]);
    translate([0, -noz_d, tip_z]) cylinder(d1 = 0.8, d2 = 5, h = tip_out);
}
module blower_ghost() translate([blower_x0, -(blower_d0 + blower_t), blower_bottom]) cube([blower_s, blower_t, blower_s]);
module plate_ghost() {
    dslab(-plate_t, 0) polygon([[plate_right_x, plate_bottom_z], [plate_right_x, plate_top_z],
        [-21, plate_top_z], [-21, -26], [-39, -26], [-39, plate_bottom_z]]);
    dslab(0, bump_h) hull() for (p = bump_holes) translate(p) circle(r = bump_r);
    translate([-21, plate_t, -21]) cube([42, 40, 42]);
}

module switch_ghost(button = true) translate([0, 0, pivot_z]) {
    dslab(arm_d1, arm_d1 + sw_t) rotate(phi_s) sw2d();
    if (button) dslab(arm_d1 + sw_t / 2 - btn_d / 2, arm_d1 + sw_t / 2 + btn_d / 2) rotate(phi_s) translate([btn_x - btn_d / 2, 0]) square([btn_d, btn_up]);
    dslab(arm_d1 + 1, arm_d1 + sw_t - 1) rotate(phi_s) translate([r_sw_in + 2, -sw_h - term_h]) square([sw_l - 4, term_h]);
}
// probe + dock ride with the duct: same place relative to the nozzle as probe_dock.scad (v3)
pr_dfront = 65.0 + (noz_d - 52.4); pr_x0 = -23 - 24.3 / 2; pr_zbot = tip_z - 7.5 + 9.75;
// Q5_probe_model.stl trips CGAL here, so the probe is 4 boxes that cover its profile (probe coords:
// y back from the cable face, z up from its bottom face; measured from the STL 12-17, cable left out)
pr_boxes = [[0, 14.1, 0, 23.7], [14.1, 24, -5.8, 9.9], [24, 31, -9.8, 0.5], [31, 32.1, 0, 7.5]];
module probe_ghost() translate([pr_x0, -pr_dfront, pr_zbot])
    for (b = pr_boxes) translate([0, b[0], b[2]]) cube([24.3, b[1] - b[0], b[3] - b[2]]);
module dock_ghost() translate([pr_x0 - 1.5, -plate_d0, pr_zbot + 26.7]) cube([24.3 + 3, plate_d0 - (pr_dfront - 14.1 - 1.8), 12]);
module cord_ghost() translate([bias_side * (cord_r + 0.6), -cord_d, pivot_z]) cylinder(d = 1.2, h = spool_up, $fn = 8);

module turning() translate([0, 0, pivot_z]) rotate([0, -B, 0]) children();

module assembly() {
    color("SteelBlue") bracket();
    color("Silver") { pulley80_ghost(); shaft_ghost(); }
    color("Gold") bearings_ghost();
    color("Black") belt_ghost();
    color("DarkOrange") spring_ghost();
    color("LimeGreen") switch_ghost();
    turning() {
        color("Tomato") cradle();
        color("DimGray") x1e_ghost();
        %blower_ghost();
        color("MediumPurple") sled();
        color("SeaGreen") adxl_ghost();
        color("SlateGray") probe_ghost();
    }
    %plate_ghost();
}

if (part == "assembly") assembly();
if (part == "bracket") rotate([-90, 0, 0]) translate([0, 0, -pivot_z]) bracket();      // back face down
if (part == "cradle") translate([0, 0, -cradle_d0]) rotate([-90, 0, 0]) cradle();   // back face down
if (part == "sled") translate([0, 0, -blk_z1]) sled();   // flat side down
if (part == "spool") spool();
// check: intersection of the turning parts with the fixed parts at angle B (empty = clear)
if (part == "check") intersection() {
    union() { bracket(); pulley80_ghost(); switch_ghost(button = false); cord_ghost(); }   // the lug pressing the button is meant
    turning() { cradle(); x1e_ghost(); blower_ghost(); sled(); adxl_ghost(plug = true); probe_ghost(); dock_ghost(); }
}
// probe + dock against the cradle (they turn together, so B = 0 is enough)
// the lug must reach the button at the trip (non-empty = good)
if (part == "check_button") intersection() { switch_ghost(); turning() cradle(); }
if (part == "check_probe") intersection() { cradle(); union() { probe_ghost(); dock_ghost(); } }
// carrier + board against everything they ride with (they turn together, so B = 0 is enough; must be empty)
if (part == "check_sled") intersection() {
    union() { translate([0, 0, 0.02]) sled(); adxl_ghost(plug = true); }
    union() { cradle(); x1e_ghost(); blower_ghost(); probe_ghost(); translate([0, -noz_d, holder_z1]) cylinder(d = 14, h = 20); }
}
if (part == "check_board") intersection() { sled(); translate([0, 0, 0.02]) adxl_ghost(plug = true); }
// screws (o = where in the slot travel): head on its seat + key straight out the front, vs bracket, pulley and
// belt. Must be empty. The switch, carrier and blower come off / tilt away for this.
module screw_path(o, grow = 0) {
    for (p = used_holes) translate([0, 0, o]) {
        dcyl(5.5 + grow, bracket_t - head_cb + 0.01, bracket_t - head_cb + 3, p[0], p[1], 32);
        dcyl(3 + grow, bracket_t - head_cb + 1, arm_d1 + 30, p[0], p[1], 32);
    }
    for (p = bump_holes) translate([0, 0, o]) {
        dcyl(5.7 + grow, bracket_t - bump_cb + 0.01, bracket_t - bump_cb + 1.65, p[0], p[1], 32);
        dcyl(2.31 + grow, bracket_t - bump_cb + 1, arm_d1 + 30, p[0], p[1], 32);   // 2 mm hex key, across corners
    }
}
if (part == "check_screws") for (o = [-slot_travel / 2, 0, slot_travel / 2]) intersection() {
    union() { bracket(); pulley80_ghost(); belt_ghost(); }
    screw_path(o);
}
// the bump screws themselves going in from the front, slots at the middle (head 5.7 all the way)
if (part == "check_screws") intersection() {
    union() { bracket(); pulley80_ghost(); belt_ghost(); }
    for (p = bump_holes) dcyl(5.7, bracket_t - bump_cb + 0.01, arm_d1 + 30, p[0], p[1], 32);
}
