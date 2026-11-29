// tilt_switch.scad - tilt (B) homing switch, mount and adjustable hard stop
// Draft 1, 2026-11-28. NOT printed or test-fitted. Uses the geometry in tilt_pivot.scad.
//
// Two new parts. Nothing already printed has to be reprinted.
//   MOUNT (fixed): bolts to the bracket's LEFT lobe (the two lower-left bracket screws, on the
//     side away from the belt). It holds the button switch above the rotor, upper left as seen from
//     the front, and carries an M3 stop screw next to the button.
//   FLAG (turns with the head): hooks round the rotor/cradle disc edge and is held by the
//     cradle screw on the side AWAY from the hotend fan (9 o'clock seen from the front, B=0).
//     Its lug presses the button when the head tilts to B_trip (tip toward -X), and lands
//     on the stop screw just after.
//
// Homing runs NEGATIVE (tip toward -X). Between the trip and +100 deg the lug only swings
// through clear space: the parts behind the hotend (d 22..40) are fixed only here, and the
// lip of the flag passes UNDER the switch (r < 23).
//
// The switch is the same Q5 button switch as the Z endstop (19.85 x 10.5 x 6.4, button 4 mm
// up, 3 mm pressed). Wire C + NC, so a broken wire reads "triggered" (fail-safe), and use
// endstop_pin: ^PC4.
//
// Coordinates as tilt_pivot.scad: origin = motor shaft on the plate front face, X right,
// Z up seen from the front, d = depth in front of the plate (world Y = -d). Angles (phi)
// are in the front view, from +X toward +Z, about the pivot. Positive B adds to phi.

include <tilt_pivot.scad>
part = "none";              // switch off tilt_pivot.scad's own output

show = "assembly";          // [assembly, mount, flag, check]
B = -95;                    // preview tilt for "assembly"

/* [Homing geometry] */
B_trip = -95;               // tilt where the switch trips (deg). The pipe needs -90.
phi_s = 120;                // front-view direction of the switch's radial line at the trip
B_max = 100;                // the lug's sweep is checked up to here ("check" view)
sweep_step = 2;              // "check" view step (deg)

/* [Switch] (same part as the Z endstop, owner's measurements 2026-11-28) */
sw_l = 19.85; sw_h = 10.5; sw_t = 6.4;
btn_up = 4.0; btn_dn = 3.0;
hole_pitch_sw = 9.5; hole_z_sw = 2.85;
btn_off = 2.2;              // button centre from the body centre, toward the C terminal (photo estimate)
btn_d = 3.4;                // ghost only
term_h = 10;                // terminal + wire room below the body (kept free)
h_trip = (btn_up + btn_dn) / 2;   // lug face height above the switch top face at the trip (assumed)
m2_tap = 1.8;

/* [Layout] */
r_sw_in = 24;               // switch inner end, from the pivot (the flag lip passes under it)
d_sw = 30;                  // switch back face depth (front face at d_sw + sw_t)
pl_d0 = 22;                 // mount plate back face (only at r >= 26.5 there: rotor flange is r 25.44)
pl_r_in = 26.5;             // mount plate inner end
lug_r = 36;                 // flag lug reach from the pivot
lug_w = 10;                 // lug thickness in the swing direction
lug_d0 = 22;                // lug back (behind d 25 only outside the rotor flange)
lip_r0 = cradle_r + 0.2;    // lip hugs the rotor boss + cradle disc (both r 19.5)
lip_r1 = 23;
lip_d0 = disc_d1 + 0.5;     // just in front of the rotor flange
tab_t = 4; tab_head_rec = 1.2;     // tab on the cradle face; screw head recess
tab_a0 = 160; tab_a1 = 200; tab_r0 = 9.5; tab_xmax = -9.3;   // keeps clear of the Bowden holder and heatsink
lug_clear = 1.5;            // fixed parts stay this far outside the lug's reach

/* [Stop screw] */
stop_d = 26;                // depth of the M3 stop screw (inside the plate)
stop_pilot = 2.5;           // M3 self-taps into PETG

/* [Bracket attachment] (bracket's lower-left lobe: plate_holes[2] and [3]) */
base_t = 4.7;               // so M3x16 ends where the old M3x8 did
bore_d = 6.5;               // key/head bores in front of the two screws
mb_x0 = -42.5; mb_x1 = -29.5;
br_r1 = 47;                 // bridge outer radius
br_a0 = 105; br_a1 = 140;   // bridge span (front view)

// ---------------------------------------------------------------- derived
sw_mid = r_sw_in + sw_l / 2;
btn_x = sw_mid - btn_off;              // C end toward the pivot
phi_lug = phi_s - B_trip;              // local frame -> cradle frame
P3 = [plate_holes[2][0], plate_holes[2][1] - pivot_z];   // pivot coordinates
P4 = [plate_holes[3][0], plate_holes[3][1] - pivot_z];
mb_z0 = P4[1] - slot_travel / 2 - bore_d / 2 - 2.5;
mb_z1 = P3[1] + slot_travel / 2 + bore_d / 2 + 2.5;
br_r0 = lug_r + lug_clear;
rim_clear_r = rim_r + flange_h + 1;   // fixed parts at d < 24.5 stay outside this
base_d1 = bracket_t + base_t;
screw_len = base_d1 - (bracket_t - head_cb - 8);   // head on the mount, tip where the old M3x8 tip was

echo(str("TILT SWITCH: trips at B=", B_trip, ". Button ", btn_x, " mm from the pivot; lug reaches ", lug_r));
echo(str("Bracket screws (lower-left lobe): M3 x ", screw_len, " replace the two M3x8"));
echo(str("Flag: the 9-o'clock cradle screw gets ", tab_t - tab_head_rec + counterbore_h, " mm longer (M3x8 -> M3x14)"));
echo(str("Stop screw: M3 x 16, ", sw_h, " mm of thread in the mount, tip ", h_trip, " above the switch face to start"));

assert(r_sw_in >= lip_r1 + 0.8, "Switch too close to the flag lip");
assert(pl_r_in >= rim_clear_r, "Mount plate rubs the rotor flange");
assert(lug_r - btn_x >= btn_d / 2 + 1, "Lug too short to cover the button");
assert(lug_r * cos(asin(h_trip / lug_r)) >= sw_mid + stop_pilot / 2 + 0.5, "Lug too short for the stop screw");
assert(abs(sw_mid - (sw_mid - hole_pitch_sw / 2)) >= stop_pilot / 2 + m2_tap / 2 + 1, "Stop screw hits the M2 pilots");

// ---------------------------------------------------------------- helpers (front-view 2D)
// in tilt_pivot.scad, dslab(d0, d1) turns 2D (x, y) into world (x, z) between depths d0..d1
module piv() translate([0, 0, pivot_z]) children();
module ann(r0, r1) difference() { circle(r = r1, $fn = 180); circle(r = r0, $fn = 180); }
module sect(r0, r1, a0, a1) sector2d(r0, r1, a0, a1);

// ---------------------------------------------------------------- the switch, local frame
// Local frame: x = along the switch's radial line, z = toward the flag (the lug arrives
// moving -z). The switch top face is z = 0; at the trip the lug face is at z = h_trip.
module local() rotate(phi_s) children();          // 2D: local -> front view
module sw2d() translate([r_sw_in, -sw_h]) square([sw_l, sw_h]);

module switch_ghost() piv() {
    %dslab(d_sw, d_sw + sw_t) local() sw2d();
    %dslab(d_sw + sw_t / 2 - btn_d / 2, d_sw + sw_t / 2 + btn_d / 2) local()
        translate([btn_x - btn_d / 2, 0]) square([btn_d, btn_up]);
    %dslab(d_sw + 1, d_sw + sw_t - 1) local() translate([r_sw_in + 2, -sw_h - term_h]) square([sw_l - 4, term_h]);
    // stop screw
    color("Silver") dslab(stop_d - 1.5, stop_d + 1.5) local() translate([sw_mid - 1.5, -sw_h - 2.4]) square([3, sw_h + 2.4 + h_trip - 0.2]);
}

// ---------------------------------------------------------------- MOUNT (fixed)
module mount() piv() difference() {
    union() {
        // block on the bracket lobe. The cone/cylinder cut keeps it clear of the rotor flange
        // (d < 22) and of the lug (d >= 22); printed front face down, the cone is a 45 deg overhang.
        difference() {
            dslab(bracket_t, pl_d0 + 8) translate([mb_x0, mb_z0]) square([mb_x1 - mb_x0, mb_z1 - mb_z0]);
            translate([0, -(pl_d0 - (br_r0 - rim_clear_r)), 0]) rotate([90, 0, 0])
                cylinder(r1 = rim_clear_r, r2 = br_r0, h = br_r0 - rim_clear_r, $fn = 180);
            translate([0, -pl_d0 + 0.01, 0]) rotate([90, 0, 0]) cylinder(r = br_r0, h = 20, $fn = 180);
        }
        // bridge, outside the lug's reach, from the block to the switch plate
        dslab(pl_d0, pl_d0 + 8) sect(br_r0, br_r1, br_a0, br_a1);
        // switch plate: the switch screws onto its front face; the stop screw runs through it
        dslab(pl_d0, d_sw) local() translate([pl_r_in, -sw_h]) square([r_sw_in + sw_l + 0.5 - pl_r_in, sw_h]);
        // bosses into the bracket's counterbore slots: they locate the mount on the bracket
        for (p = [P3, P4]) dslab(bracket_t - head_cb + 0.2, bracket_t + 0.01) vslot(p, 5.9);
    }
    for (p = [P3, P4]) {
        dslab(bracket_t - head_cb, base_d1) vslot(p, m3_clear);
        dslab(base_d1, pl_d0 + 9) vslot(p, bore_d);      // head + hex key bores
    }
    // M2 self-tap pilots for the switch
    for (s = [-1, 1]) dslab(d_sw - 4.4, d_sw + 1) local()
        translate([sw_mid + s * hole_pitch_sw / 2, -sw_h + hole_z_sw]) circle(d = m2_tap, $fn = 24);
    // M3 stop screw pilot: along the swing, through the plate, tip toward the flag
    rotate([0, -phi_s, 0]) translate([sw_mid, -stop_d, -sw_h - 1]) cylinder(d = stop_pilot, h = sw_h + 2, $fn = 24);
}

// ---------------------------------------------------------------- FLAG (turns with the head, cradle frame)
module lug2d() rotate(phi_lug) intersection() {
    ann(lip_r0, lug_r);
    translate([0, h_trip]) square([lug_r + 1, lug_w]);
}
// Fits from the side (no boss): lay it on the cradle face, lip against the disc edge, screw.
// Printed front face (d = cradle_d1 + tab_t) down: the front layer is under everything, so
// nothing overhangs. Front layer kept at x <= tab_xmax (Bowden holder, tab, heatsink).
module flag2d() union() {                       // everything behind the cradle face, front view
    lug2d();
    sect(lip_r0, lip_r1, tab_a0, phi_lug + 20);
}
module flag() difference() {
    union() {
        dslab(lip_d0, cradle_d1) flag2d();
        // lug behind the rotor boss front (d < lip_d0): only outside the rotor flange
        dslab(lug_d0, lip_d0 + 0.01) intersection() { lug2d(); ann(rim_r + flange_h + 0.5, lug_r + 1); }
        // front layer on the cradle face: tab under the 9-o'clock screw + everything above
        dslab(cradle_d1, cradle_d1 + tab_t) intersection() {
            union() { flag2d(); sect(tab_r0, lip_r1, tab_a0, tab_a1); }
            translate([-60, -60]) square([60 + tab_xmax, 120]);
        }
    }
    dcyl(m3_clear, cradle_d1 - 1, cradle_d1 + tab_t + 1, -mount_r, 0);
    dcyl(counterbore_d, cradle_d1 + tab_t - tab_head_rec, cradle_d1 + tab_t + 1, -mount_r, 0);
}

// ---------------------------------------------------------------- views
module rotating(b) piv() rotate([0, -b, 0]) children();

if (show == "assembly") {
    color("SteelBlue", 0.5) bracket();
    rotating(B) { color("Orange", 0.6) rotor(); color("Tomato", 0.6) cradle(); color("DimGray", 0.5) x1e_ghost(); }
    rotating(B) color("Gold") flag();
    color("MediumSeaGreen") mount();
    switch_ghost();
}
if (show == "mount")   // printed front face (d = 30) down
    translate([0, 0, d_sw]) rotate([90, 0, 0]) mount();
if (show == "flag")    // printed tab face down
    translate([0, 0, cradle_d1 + tab_t]) rotate([90, 0, 0]) flag();
// interference check: the mount against the lug's whole sweep (should render EMPTY)
if (show == "check")
    intersection() {
        mount();
        union() for (b = [B_trip + 0.3 : sweep_step : B_max]) rotating(b) flag();
    }
// rotor as plain cylinders (its 76 teeth make CGAL very slow)
module rotor_env() { dcyl(2 * (rim_r + flange_h), rot_d0, disc_d1); dcyl(2 * flange_r, disc_d1 - 0.01, rot_d1); }
if (show == "check_mount")    // mount against bracket, belt and rotor: should render EMPTY
    intersection() { mount(); union() { bracket(); belt_ghost(); piv() rotor_env(); } }
if (show == "check_flag")     // flag against rotor, cradle and hotend: should render EMPTY
    piv() intersection() { flag(); union() { rotor_env(); cradle(); x1e_ghost(); } }
