// turntable270.scad - 270 mm rotary table (C axis) on the CR-10S Pro Y carriage. Frame draft 1, 2026-12-14.
// NOT printed or test-fitted. Replaces the bed-mounted 126 mm prototype (turntable.scad, kept as is).
//
// How it works (owner decisions 2026-12-14): the stock bed comes off. A printed FRAME floats on the 4
// stock levelling springs + knobs over the Y carriage's 4 corner holes (M4 clearance, 251.2 x 239.9 c-c (revised 12-14),
// tape-measured: check with carriage_template.stl). The frame holds the bearing housing at the centre
// and the motor tower behind it. A hardened 8 mm rod turns in 2 x 608-2RS; the metal 80T GT2 pulley
// (8 mm bore) is set-screwed on the rod above the housing, and a rigid 8 mm flange coupling on the rod
// top bolts to the DECK: a bought 270 mm disc (owner 2026-12-18; the stock bed is no longer cut), carrying
// a magnet sheet and a 270 PEI spring steel sheet. Unheated (heater + slip ring deferred), so C turns without limit.
// Motor (spare Q5 NEMA17, shaft up, 20T) hangs from the tower top, 260 mm 2GT loop, 4:1 as before.
//
// Load path: deck -> coupling -> rod -> 80T pulley hub -> thin washer (inner race only) -> upper
// bearing -> the housing's centre lip. A printed clamp collar under the lower bearing stops the rod
// lifting (it shares the lip the other way). No inner-race spacer needed.
//
// Coordinates: origin = table axis at the frame's underside (= top of the springs), Z up, +Y = back
// (motor behind the table, as before), X = the printer's X.
//
// Real parts: flange coupling + springs 2026-12-18, 80T pulley 2026-12-19 (owner's STEP files).
// The rod is 8 x 100 as ordered: this stack needs it CUT (see the echo) or the deck sits higher.
//
// PRINTED DECK (owner 2026-12-21): tapped 3 mm aluminium could not hold threads, so the deck is now a printed
// 270 disc with a 3 mm recess on top for the 254 x 3 aluminium disc (glued in, stiffens the print), then the
// magnet sheet + PEI over both. Coupling and flag bolt on with M3 x 10 countersunk screws from the top (heads
// flush in the recess floor, under the aluminium) and nuts underneath: no plastic or aluminium threads.
// A 1 mm pocket on the underside centres the deck on the coupling flange; the flag keys into a socket.
// Before this: turntable270_before_printed_deck.scad.

part = "assembly";   // [assembly, frame, collar, washer, flag, deck, section, check, check_deck, drill, check_drill]

/* [Carriage and springs] */
hole_dx = 251.2; hole_dy = 239.9;   // corner hole centres (owner 12-14, revised from 249.2 x 242.9; template check pending)
m4_hole = 4.5;
spring_d = 8;        // stock spring outside diameter (owner 12-18; seat recess under each pad)
spring_h = 15;       // spring height (owner 12-18)
spring_seat = 1.5;   // the spring sits this deep in the pad
frame_up = spring_h - spring_seat;   // frame underside above the carriage (less as the knobs squeeze the spring)
screw_top = 6.75;    // tallest wheel/belt screw head above the carriage (owner)
// Belt-end clamp screws on the carriage, under the hub (owner 12-15, measured with carriage_template on the
// carriage, facing the printer's front): centre 103.8 in from the inside edge of the template's RIGHT (+X)
// bar; 1st screw 106 back from the inside edge of the FRONT (-Y) bar, 2nd 20 further back. Heads 7 x 3.5.
// The frame gets a recess over each from below (webbing unchanged), deep enough even if it sits flat on the carriage.
tpl_bar_w = 10;      // carriage_template.scad bar width (its bars are centred on the hole lines)
belt_screw_x = hole_dx / 2 - tpl_bar_w / 2 - 103.8;                    // = +16.8
belt_screw_y0 = -hole_dy / 2 + tpl_bar_w / 2 + 106;                    // = -8.95
belt_screws = [[belt_screw_x, belt_screw_y0], [belt_screw_x, belt_screw_y0 + 20]];
belt_head_d = 7; belt_head_h = 3.5;
belt_rec_d = 10;     // 1.5 mm all round for measuring error
belt_rec_h = belt_head_h + 1;   // 4.5 deep: clears the heads even with the frame resting on the carriage

/* [Motor and belt] (same motor, belt and 4:1 as turntable.scad) */
motor_len = 39.4; motor_s = 42.3; motor_hole = 31 / 2; motor_boss_d = 22;
motor_clear = 6.5;   // motor back cap above the frame underside: level with the plate top (plate_t + 0.5), so it slides clear
                     // of the plate and its plug clears the ring (owner 12-20: at 0.6 the plug hit the ring, belt could not be tightened)
plug_notch_w = 18;   // notch in the ring rib behind the motor for the motor plug (owner 12-20)
pulley_tc = 13;      // 20T tooth centre above the motor face: SLIDE IT UP 1 (measured 12 on 12-12; movable +6/-4).
                     // The real 80T flanges add 1 mm each side of the belt, so its belt plane sits 1 higher.
loop_t = 130; big_t = 80; small_t = 20;
slot_back = 2; slot_fwd = 12;  // motor travel toward / away from the table (prototype lesson 12-13; fwd 8 -> 12, 12-20)

/* [80T pulley] (real part, from the owner's parts.STEP 2026-12-19; 8 mm bore, hub below the teeth, 18 overall) */
pul_od = 55;         // over the flanges
pul_teeth_h = 11;    // teeth 7 + 2 flanges x 2, centred on the belt plane
pul_hub_d = 30;      // hub diameter
pul_hub_h = 7;       // hub height below the lower flange

/* [Flange coupling] (real part, from the owner's flange.STEP 2026-12-18) */
cpl_len = 13;        // overall, flange face to hub end
cpl_fl_d = 32; cpl_fl_t = 3; cpl_hub_d = 16;
cpl_bore = 8.04;
cpl_bc = 24.1; cpl_bolt_d = 3.8;   // 4 holes at 90 deg
cpl_ss_d = 3.1; cpl_ss_z = 8.04;   // 2 opposed set screw holes: distance from the flange (deck) face;
                                   // on a line 45 deg from the bolt holes
cpl_gap = 4;         // 80T pulley top -> hub end. The coupling clamps anywhere on the rod, so this holds the
                     // deck at Z 81.4 (75.5 before the motor was raised 12-20; switch post follows). 1 is the minimum.

/* [Bearings] 608-2RS */
brg_od = 22; brg_id = 8; brg_w = 7; brg_fit = 0.15;
brg_sp = 24;         // centre to centre
lip_d = 16;          // centre lip: touches the outer races only (608 inner race OD ~12)
washer_t = 1; washer_od = 11.5;   // inner-race-only thrust washer under the 80T hub (printed or 8x12x1 shim)
collar_h = 8; collar_d = 19;

/* [Deck] */
deck_d = 270; disc_t = 3;        // bought aluminium disc (owner 12-18)
mag_t = 1.5; sheet_t = 0.8;      // magnet sheet + PEI spring steel sheet on top (owner 12-18)
disc_d = 254;                    // the aluminium disc in the recess (owner 12-21: the 254 scrap disc)
pd_floor = 5;        // printed deck: plastic under the recess (incl. the 1 mm coupling pocket)
pd_pocket = 1;       // underside pocket for the coupling flange (centres the deck)
pd_rec_c = 5;         // radial gap, aluminium disc to recess wall: 264 recess, the disc is out of round (owner 12-22); 3 mm rim left
csk_d = 7; csk_extra = 0.2;   // M3 countersunk head (ISO 10642 dk 6.72) seat, sunk 0.2 below the recess floor
sock_d = 1.5; sock_c = 0.2;   // flag socket depth in the deck underside, clearance all round
nut_af = 5.5; nut_h = 2.4;    // M3 nut
deck_t = pd_floor - pd_pocket + disc_t + mag_t + sheet_t;   // flange face -> PEI top, 9.3

/* [Homing] C home = a cam flag under the deck edge passing the spare button switch (C + NC, as Z and
   tilt) on a post at the front (-Y) of the frame. The flag's base face misses the button by sw_gap; only
   its bump presses it (by lift - gap), so the flag can pass either way. Home in the direction that
   climbs the STEEP face (that edge is the repeatable one). Big radius = small angle error. */
flag_r = 100;        // flag outer (cam) face base radius
flag_depth = 8;      // radial thickness of the flag body (inward from flag_r)
flag_h = 13;         // hangs this far below the deck underside
flag_lift = 1.2; sw_gap = 0.4;   // bump presses the button 0.8 (switch slots give +-2 to set it)
flag_steep = 4; flag_ramp = 20; flag_pad = 10;   // arc mm: steep face, ramp back, plain flag each end
flag_tab_t = 4;      // mounting tab under the deck (+ sock_d up into the socket): 2 x M3 x 10 countersunk from the top, nuts in hex traps
/* Roller flag (12-22): the owner has no Q5 switch, but 3 standard 20 mm microswitches (plain, lever, roller lever). Their button
   is ~1 proud (not 4), the lever ~4.4 and the roller ~10, so the Q5 cam (flag_r, flag_lift, sw_gap) never pressed the first two and always
   pressed the roller. The Q5 numbers stay because the PRINTED post is placed from them; the cam below is for the ROLLER. */
cam_base = 91;       // everything but the bump stays inside this radius (the free roller reaches ~r 95)
cam_peak = 98.8;     // bump top: roller trips near r 98, bottoms past ~r 99.3 (switch in mid-slot; +-2 to set it)
cam_top = 4;         // arc mm at full height; the rest of the flag's width is two equal ramps, so it passes both ways
sw_l = 19.85; sw_h = 10.5; sw_t = 6.4; btn_up = 4.0; btn_dn = 3.0;   // same switch as turntable.scad
hole_pitch_sw = 9.5; hole_e_sw = 2.85; btn_off = 2.2; m2_tap = 1.8;

/* [Deck drill template] sits on the disc's underside, 3 lips over its edge; guides all 6 M3 tap holes */
dt_t = 8;            // thickness = length of the drill guides
dt_bore = 2.7;       // guide for a 2.5 drill (M3 tap size)
dt_clear = 0.3;      // radial gap, lips to disc edge (raise it if the print will not go on)
dt_lip_h = 2.5; dt_lip_t = 4; dt_lip_a = 8;   // lip: less than disc_t so the disc still lies flat; half-angle
dt_hub_r = 22; dt_arm_w = 16; dt_flag_w = 34;

/* [Frame] */
plate_t = 6;         // frame plate
ring_r = 120; ring_w = 12;
spoke_w = 14; rib_w = 5; rib_h = 14;   // diagonal spokes with a centre rib on top
pad_d = 20;
hous_wall = 5;
tower_wall = 5; tower_top_t = 4;
gap = 1;             // running clearance, rotating vs fixed

$fn = 96;

// ---------- derived ----------
P = 2;
big_pr = big_t * P / (2 * PI);  small_pr = small_t * P / (2 * PI);
L = loop_t * P;
function belt_len(c) = 2 * c + PI * (big_pr + small_pr) + pow(big_pr - small_pr, 2) / c;
function solve_c(lo, hi, n) = n == 0 ? (lo + hi) / 2
    : (belt_len((lo + hi) / 2) > L ? solve_c(lo, (lo + hi) / 2, n - 1) : solve_c((lo + hi) / 2, hi, n - 1));
motor_y = solve_c(40, 120, 40);           // ~77.7 for the 260 loop

motor_face = motor_clear + motor_len;     // = tower top plate underside
belt_z = motor_face + pulley_tc;
pul_z0 = belt_z - pul_teeth_h / 2 - pul_hub_h;   // hub bottom
pul_z1 = belt_z + pul_teeth_h / 2;
brg2_z1 = pul_z0 - washer_t;  brg2_z0 = brg2_z1 - brg_w;   // upper bearing
brg1_z0 = brg2_z0 - brg_sp;   brg1_z1 = brg1_z0 + brg_w;   // lower bearing
collar_z1 = brg1_z0 - washer_t / 2;  collar_z0 = collar_z1 - collar_h;
cpl_z0 = pul_z1 + cpl_gap;
deck_z0 = cpl_z0 + cpl_len;  deck_z1 = deck_z0 + deck_t;   // deck_z0 = coupling flange face
pd_zb = deck_z0 - pd_pocket;                               // printed deck underside
pd_zt = pd_zb + pd_floor + disc_t;                         // printed deck top = aluminium top
rod_z0 = collar_z0;  rod_z1 = deck_z0 - 1;
rod_len = rod_z1 - rod_z0;
hous_r = brg_od / 2 + hous_wall;
hx = hole_dx / 2; hy = hole_dy / 2;
diag = atan2(hy, hx);
tw_x = motor_s / 2 + 0.5;                 // pocket half-width
tw_y0 = motor_y - motor_s / 2 - slot_back - 0.5;
tw_y1 = motor_y + motor_s / 2 + slot_fwd + 0.5;

echo(str("Belt plane Z ", belt_z, ". Deck underside Z ", deck_z0, ", deck top Z ", deck_z1,
         " above the frame underside (+ ", frame_up, " on the springs = ", deck_z1 + frame_up, " above the carriage)."));
echo(str("ROD LENGTH needed ", rod_len, " mm (ordered 100: cut ", 100 - rod_len, ")."));
echo(str("Coupling Z ", cpl_z0, "-", deck_z0, ", set screws at Z ", deck_z0 - cpl_ss_z, " = ",
         rod_z1 - (deck_z0 - cpl_ss_z), " below the rod top (grind 2 opposed flats there)."));
echo(str("Bearings: lower Z ", brg1_z0, "-", brg1_z1, ", upper Z ", brg2_z0, "-", brg2_z1,
         ". Collar Z ", collar_z0, "-", collar_z1, ". Motor at Y ", motor_y, "."));
echo(str("Belt screw recesses at ", belt_screws, ", d ", belt_rec_d, " x ", belt_rec_h, " deep; wall to the bearing bore ",
         min([for (p = belt_screws) norm(p)]) - belt_rec_d / 2 - (brg_od + brg_fit) / 2, " mm."));
echo(str("Corner bolts: M4 x ", plate_t + frame_up, " + carriage plate + knob thread (reuse the stock bolts if long enough)."));
flag_z0 = deck_z0 - flag_h;
sw_z0 = deck_z0 - flag_h / 2 - sw_t / 2;        // switch body bottom (button at the flag's mid-height)
sw_y = -(flag_r + sw_gap + btn_up);              // switch face toward the axis (button points +Y)
deg = 180 / (PI * flag_r);                       // degrees per mm of arc at the flag face
fa_steep = flag_steep * deg; fa_ramp = flag_ramp * deg; fa_pad = flag_pad * deg;
echo(str("Switch post: button at Y ", sw_y + btn_up, ", body Z ", sw_z0, "-", sw_z0 + sw_t,
         ". Flag Z ", flag_z0, "-", deck_z0, ", r ", flag_r - flag_depth, "-", flag_r + flag_lift,
         ", arc ", fa_steep + fa_ramp + 2 * fa_pad, " deg."));
assert(cpl_gap >= gap, "Coupling hub rubs the 80T pulley");
assert(collar_z0 >= 0, "Collar/rod would hang below the frame: lower the belt plane or shorten brg_sp");
assert(frame_up > screw_top + 1, "Frame underside too close to the carriage screw heads");
assert(tw_y0 - tower_wall > pul_od / 2 + gap, "Motor tower hits the 80T pulley");
assert(motor_y - motor_s / 2 - slot_back > pul_od / 2 + 2, "Motor body hits the 80T pulley");
assert(tw_y1 + 0 < ring_r - ring_w / 2 + 12, "Tower runs past the ring");

// ---------- helpers ----------
module slot2d(len, d) hull() for (y = [0, len]) translate([0, y]) circle(d = d, $fn = 32);
module spoke2d(a, r0, r1, w) hull() {
    rotate(a) translate([r0, 0]) circle(d = w);
    rotate(a) translate([r1, 0]) circle(d = w);
}
corners = [for (sx = [-1, 1], sy = [-1, 1]) [sx * hx, sy * hy]];
pad_r = norm([hx, hy]);
diags = [diag, 180 - diag, 180 + diag, -diag];

// ---------- frame ----------
module frame2d() union() {
    difference() { circle(r = ring_r + ring_w / 2); circle(r = ring_r - ring_w / 2); }
    for (a = diags) spoke2d(a, 0, pad_r, spoke_w);
    for (c = corners) translate(c) circle(d = pad_d);
    circle(r = hous_r + 6);
    // tower footprint, tied into the ring
    translate([-tw_x - tower_wall, tw_y0 - tower_wall]) square([2 * (tw_x + tower_wall), ring_r - (tw_y0 - tower_wall)]);
    // -Y and +-X spokes (stiffen the ring against the housing)
    for (a = [0, 180, 270]) spoke2d(a, 0, ring_r, spoke_w);
}

module frame() difference() {
    union() {
        linear_extrude(plate_t) frame2d();
        // ribs on the spokes (diagonals to the ring; straight ones too)
        for (a = [0, 180, 270]) linear_extrude(plate_t + rib_h)
            spoke2d(a, hous_r - 1, ring_r, rib_w);
        for (a = diags) linear_extrude(plate_t + rib_h)      // diagonals run on out to the corner pads
            spoke2d(a, hous_r - 1, pad_r - pad_d / 2 - 2, rib_w);
        // ring rib (outer edge)
        linear_extrude(plate_t + rib_h / 2) difference() {
            circle(r = ring_r + ring_w / 2); circle(r = ring_r + ring_w / 2 - rib_w);
        }
        // bearing housing
        cylinder(r = hous_r, h = brg2_z1);
        cylinder(r1 = hous_r + 8, r2 = hous_r, h = plate_t + 10);   // fillet into the plate
        // motor tower: side walls + front wall + top plate (back open for the cable)
        for (s = [-1, 1]) translate([s > 0 ? tw_x : -tw_x - tower_wall, tw_y0 - tower_wall, 0])
            cube([tower_wall, tw_y1 - tw_y0 + tower_wall, motor_face + tower_top_t]);
        translate([-tw_x - tower_wall, tw_y0 - tower_wall, 0])
            cube([2 * (tw_x + tower_wall), tower_wall, motor_face + tower_top_t]);
        translate([-tw_x - tower_wall, tw_y0 - tower_wall, motor_face])
            cube([2 * (tw_x + tower_wall), tw_y1 - tw_y0 + tower_wall, tower_top_t]);
        switch_post();
    }
    // bearing bores (from below and above) and the lip between
    translate([0, 0, -1]) cylinder(d = brg_od + brg_fit, h = brg1_z1 + 1);
    translate([0, 0, brg2_z0]) cylinder(d = brg_od + brg_fit, h = brg_w + 1);
    translate([0, 0, -1]) cylinder(d = lip_d, h = brg2_z1 + 2);
    // collar access windows (tighten the collar's M3 through these)
    for (a = [0, 180]) rotate(a) translate([0, -6, collar_z0 + 1]) cube([hous_r + 10, 12, collar_h - 2]);
    // motor pocket, open through the plate so the motor goes in from below; it hangs from the top plate,
    // its back cap level with the plate top (owner 12-20: a closed bottom left no way in)
    translate([-tw_x, tw_y0, -1]) cube([2 * tw_x, tw_y1 - tw_y0, motor_face + 1]);
    // plug notch: through the raised ring rib behind the motor, down to the plate top
    translate([-plug_notch_w / 2, tw_y0, plate_t]) cube([plug_notch_w, ring_r + ring_w, rib_h]);
    // top plate slots: pilot boss + 4 x M3 (motor slides in Y)
    translate([0, motor_y - slot_back, motor_face - 1]) linear_extrude(tower_top_t + 2) {
        slot2d(slot_back + slot_fwd, motor_boss_d + 0.6);
        for (sx = [-1, 1], sy = [-1, 1]) translate([sx * motor_hole, sy * motor_hole])
            slot2d(slot_back + slot_fwd, 3.4);
    }
    // switch M2 slots (self-tap into the post; slots move the switch +-2 in Y to set the press)
    for (s = [-1, 1]) translate([btn_off + s * hole_pitch_sw / 2, sw_y - sw_h + hole_e_sw - 2, sw_z0 - 12])
        linear_extrude(13) slot2d(4, m2_tap);
    // recesses over the carriage's belt-end clamp screws (from below)
    for (p = belt_screws) translate([p[0], p[1], -1]) cylinder(d = belt_rec_d, h = belt_rec_h + 1, $fn = 48);
    // corner bolt holes + spring seats underneath
    for (c = corners) translate(c) {
        translate([0, 0, -1]) cylinder(d = m4_hole, h = plate_t + 2);
        translate([0, 0, -1]) cylinder(d = spring_d + 0.6, h = 1 + spring_seat);
    }
}

// switch post: a hollow column from the -Y spoke / ring up to the switch, top face = switch seat
module switch_post() {
    px0 = btn_off - sw_l / 2 - 3; pw = sw_l + 6;
    py0 = sw_y - sw_h - 3;        pd = sw_h + 3 - 1;   // stays 1 mm behind the switch face
    translate([px0, py0, 0]) cube([pw, pd, sw_z0]);   // solid (the slicer's infill hollows it)
    // gussets to the plate, either side in X
    for (s = [-1, 1]) hull() {
        translate([s > 0 ? px0 + pw - 1 : px0, py0, 0]) cube([1, pd, sw_z0 * 0.6]);
        translate([s > 0 ? px0 + pw + 18 : px0 - 19, py0, 0]) cube([1, pd, plate_t]);
    }
}

// ---------- small printed parts ----------
module collar() difference() {   // clamp collar under the lower bearing; M3 x 10 pinch bolt + nut
    union() {
        cylinder(d = collar_d, h = collar_h - washer_t / 2);
        cylinder(d = washer_od, h = collar_h);   // boss on the inner race only
    }
    translate([0, 0, -1]) cylinder(d = brg_id + 0.2, h = collar_h + 2);
    translate([0, -0.75, -1]) cube([collar_d, 1.5, collar_h + 2]);         // slit
    translate([6.5, 0, collar_h / 2 - 0.5]) rotate([90, 0, 0]) {
        cylinder(d = 3.4, h = 20, center = true);
        translate([0, 0, 4]) cylinder(d = 6.4, h = 10, $fn = 6);          // nut trap
    }
}
// homing flag: bolts to the deck underside; outer face = symmetric cam for the roller switch
fa_mid = (fa_steep + fa_ramp) / 2;  fa_half = fa_mid + fa_pad;  fa_top = cam_top / 2 * deg;
function flag_rad(a) = cam_peak - (cam_peak - cam_base) * max(0, (abs(a - fa_mid) - fa_top) / (fa_half - fa_top));
module flag2d() let(a0 = -fa_pad, a1 = fa_steep + fa_ramp + fa_pad, n = 120)
    polygon(concat(
        [for (i = [0 : n]) let(a = a0 + (a1 - a0) * i / n) flag_rad(a) * [cos(a - 90), sin(a - 90)]],
        [for (i = [n : -1 : 0]) let(a = a0 + (a1 - a0) * i / n) (cam_base - 3) * [cos(a - 90), sin(a - 90)]]));
flag_hole_r = flag_r - flag_depth - 7;           // the flag's 2 screw holes (flag and drill template)
flag_hole_a = let(a0 = -fa_pad, a1 = fa_steep + fa_ramp + fa_pad) [a0 + 0.35 * (a1 - a0), a1 - 0.2 * (a1 - a0)];
module tab2d() let(a0 = -fa_pad, a1 = fa_steep + fa_ramp + fa_pad) hull() for (a = [a0, a1])
    for (r = [flag_r - flag_depth - 12, flag_r - flag_depth + 1]) rotate(a - 90) translate([r, 0]) circle(d = 8);
flag_holes = [for (a = flag_hole_a) flag_hole_r * [cos(a - 90), sin(a - 90)]];
module flag_at_deck() difference() {   // in table coordinates (steep face at -Y = the switch, angle 0)
    union() {
        intersection() {   // cam; 45 deg under-cut toward the deck so it prints key-down without support
            translate([0, 0, flag_z0]) linear_extrude(pd_zb - flag_z0) flag2d();
            rotate_extrude($fn = 360) polygon([[0, flag_z0 - 1], [100, flag_z0 - 1], [100, pd_zb - 5.6], [94.4, pd_zb], [0, pd_zb]]);
        }
        translate([0, 0, pd_zb]) linear_extrude(sock_d) tab2d();                 // key, fills the deck socket
        translate([0, 0, pd_zb - flag_tab_t]) linear_extrude(flag_tab_t)         // tab, kept clear of the roller
            intersection() { tab2d(); circle(r = cam_base, $fn = 360); }
    }
    for (p = flag_holes) translate([p[0], p[1], pd_zb - flag_tab_t - flag_h]) {
        cylinder(d = 3.4, h = flag_h + flag_tab_t + sock_d + 1);
        cylinder(d = nut_af / cos(30) + 0.3, h = flag_h + nut_h + 0.3, $fn = 6);   // nut trap, open below
    }
}
module m3_csk(p, z_top, len) translate([p[0], p[1], 0]) {   // countersunk M3 clearance, head seat at z_top
    translate([0, 0, z_top - len]) cylinder(d = 3.4, h = len + 1);
    translate([0, 0, z_top - csk_extra - (csk_d - 3.4) / 2]) cylinder(d1 = 3.4, d2 = csk_d, h = (csk_d - 3.4) / 2);
    translate([0, 0, z_top - csk_extra]) cylinder(d = csk_d, h = csk_extra + disc_t + 1);
}
module printed_deck() difference() {   // table coordinates; prints as it sits (underside on the bed)
    translate([0, 0, pd_zb]) cylinder(d = deck_d, h = pd_floor + disc_t, $fn = 360);
    translate([0, 0, pd_zb + pd_floor]) cylinder(d = disc_d + 2 * pd_rec_c, h = disc_t + 1, $fn = 360);   // recess
    translate([0, 0, pd_zb - 1]) cylinder(d = cpl_fl_d + 0.3, h = pd_pocket + 1);                     // flange pocket
    translate([0, 0, pd_zb - 1]) linear_extrude(sock_d + 1) offset(delta = sock_c) tab2d();            // flag socket
    for (p = concat(cpl_holes, flag_holes)) m3_csk(p, pd_zb + pd_floor, 20);
}
// drill template, z = 0 on the disc face, lips down. Same hole numbers as the coupling and the flag.
dt_a = (flag_hole_a[0] + flag_hole_a[1]) / 2 - 90;   // the flag arm's direction
cpl_holes = [for (i = [0 : 3]) cpl_bc / 2 * [cos(dt_a + 45 + 90 * i), sin(dt_a + 45 + 90 * i)]];
dt_holes = concat(cpl_holes, [for (a = flag_hole_a) flag_hole_r * [cos(a - 90), sin(a - 90)]]);
module drill_template() difference() {
    union() {
        linear_extrude(dt_t) intersection() {
            circle(r = deck_d / 2 + dt_clear + dt_lip_t, $fn = 360);
            union() {
                circle(r = dt_hub_r);
                for (i = [0 : 2]) rotate(dt_a + 120 * i) translate([0, -dt_arm_w / 2]) square([deck_d, dt_arm_w]);
                rotate(dt_a) translate([flag_hole_r, 0]) square([20, dt_flag_w], center = true);
                dt_lips();
            }
        }
        translate([0, 0, -dt_lip_h]) linear_extrude(dt_lip_h + 1) dt_lips();
    }
    for (p = dt_holes) translate([p[0], p[1], -1]) {
        cylinder(d = dt_bore, h = dt_t + 2);
        translate([0, 0, dt_t + 0.2]) cylinder(d1 = dt_bore, d2 = dt_bore + 1.6, h = 0.81);   // lead-in
    }
}
module dt_lips() for (i = [0 : 2]) intersection() {
    difference() {
        circle(r = deck_d / 2 + dt_clear + dt_lip_t, $fn = 360);
        circle(r = deck_d / 2 + dt_clear, $fn = 360);
    }
    rotate(dt_a + 120 * i) polygon([[0, 0], 200 * [cos(dt_lip_a), -sin(dt_lip_a)], 200 * [cos(dt_lip_a), sin(dt_lip_a)]]);
}
module washer() difference() { cylinder(d = washer_od, h = washer_t); translate([0, 0, -1]) cylinder(d = brg_id + 0.3, h = 3); }

// ---------- ghosts (bought parts) ----------
module rotating() {   // everything that turns, as a solid envelope (+gap) for the check
    translate([0, 0, rod_z0]) cylinder(d = brg_id, h = rod_len);
    translate([0, 0, collar_z0]) cylinder(d = collar_d, h = collar_h);
    translate([0, 0, pul_z0]) cylinder(d = pul_hub_d, h = pul_hub_h);
    translate([0, 0, pul_z0 + pul_hub_h]) cylinder(d = pul_od, h = pul_teeth_h);
    translate([0, 0, cpl_z0]) cylinder(d = cpl_hub_d, h = cpl_len - cpl_fl_t);
    translate([0, 0, deck_z0 - cpl_fl_t]) cylinder(d = cpl_fl_d, h = cpl_fl_t);
    translate([0, 0, pd_zb]) cylinder(d = deck_d, h = deck_z1 - pd_zb);   // printed deck + aluminium + magnet + PEI
    flag_at_deck();
    for (p = cpl_holes) translate([p[0], p[1], deck_z0 - cpl_fl_t - nut_h]) cylinder(d = nut_af / cos(30), h = nut_h, $fn = 6);   // nuts
}
module flag_swept() rotate_extrude($fn = 180) translate([flag_r - flag_depth - 16, flag_z0])
    square([flag_depth + 16 + flag_lift, flag_h]);   // everything the flag/tab can occupy at any angle
module belt_heads(c = 0) for (p = belt_screws)   // carriage screw heads, frame flat on the carriage
    translate([p[0], p[1], -1]) cylinder(d = belt_head_d + 2 * c, h = 1 + belt_head_h + c, $fn = 48);
module motor_ghost(dy = 0) {
    translate([-motor_s / 2, motor_y + dy - motor_s / 2, motor_clear]) cube([motor_s, motor_s, motor_len]);
    translate([0, motor_y + dy, motor_face]) cylinder(r = small_pr + 1, h = pulley_tc + 5);
}

if (part == "frame") frame();
else if (part == "collar") collar();
else if (part == "washer") washer();
else if (part == "flag") translate([0, 0, pd_zb + sock_d]) rotate([180, 0, 0]) flag_at_deck();   // print tab-down
else if (part == "deck") translate([0, 0, -pd_zb]) printed_deck();   // print as it sits, underside on the bed
else if (part == "check_deck") {   // must render EMPTY: flag vs deck, screws vs the aluminium, nuts vs the coupling hub
    intersection() { printed_deck(); flag_at_deck(); }
    for (p = concat(cpl_holes, flag_holes)) intersection() {   // screw head top must sit at/below the recess floor
        translate([0, 0, pd_zb + pd_floor]) cylinder(d = disc_d, h = disc_t);
        translate([p[0], p[1], pd_zb + pd_floor - csk_extra - 1.86]) cylinder(d = 6.72, h = 1.86);
    }
    intersection() { translate([0, 0, cpl_z0]) cylinder(d = cpl_hub_d, h = cpl_len);
        for (p = cpl_holes) translate([p[0], p[1], deck_z0 - cpl_fl_t - nut_h]) cylinder(d = nut_af / cos(30), h = nut_h, $fn = 6); }
}
else if (part == "drill") translate([0, 0, dt_t]) rotate([180, 0, 0]) drill_template();   // print lips up
else if (part == "check_drill") {   // must render EMPTY: template vs disc, and M3 screws at the holes vs the flag
    intersection() { drill_template(); translate([0, 0, -disc_t - 0.01]) cylinder(d = deck_d, h = disc_t, $fn = 360); }
    intersection() { flag_at_deck(); for (p = dt_holes) translate([p[0], p[1], deck_z0 - 30]) cylinder(d = 3, h = 31); }
}
else if (part == "section") difference() {
    union() { color("orange") frame(); color("silver") rotating(); color("dimgray") motor_ghost(); }
    translate([0, -300, -50]) cube([300, 600, 200]);
}
else if (part == "check") {   // must render EMPTY
    intersection() { frame(); minkowski() { rotating(); cube(2 * gap - 0.01, center = true); } }
    // flag swept all the way round vs the frame, except the switch itself (the button is meant to touch)
    intersection() { frame(); minkowski() { flag_swept(); cube(2 * gap - 0.01, center = true); } }
    for (dy = [-slot_back, slot_fwd]) intersection() { frame(); motor_ghost(dy); }
    for (dy = [-slot_back, slot_fwd]) intersection() { rotating(); motor_ghost(dy); }
    // belt clamp screw heads (+0.5 all round), frame resting ON the carriage (worst case)
    intersection() { frame(); belt_heads(0.5); }
}
else {
    color("orange") frame();
    color("silver", 0.8) rotating();
    color("dimgray") motor_ghost();
    color("red") belt_heads();
    color("red") translate([btn_off - sw_l / 2, sw_y - sw_h, sw_z0]) cube([sw_l, sw_h, sw_t]);
    color("red") translate([-1, sw_y, sw_z0 + sw_t / 2 - 1]) cube([2, btn_up, 2]);
    color("black") translate([0, 0, deck_z1]) cylinder(d = deck_d, h = 0.1);
    color("steelblue") printed_deck();
}
