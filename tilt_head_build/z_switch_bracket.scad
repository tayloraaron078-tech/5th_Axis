// z_switch_bracket.scad - bed-edge Z endstop for the CR-10S Pro tilt head.
// Draft 2, 2026-11-28, built on the owner's measurements.
//
// The nozzle presses the switch button straight down at B=0 (Voron-style Z endstop),
// so nothing sits under the gantry and tilted moves near the bed can still go below Z0.
//
// The bracket clamps the bed edge like a binder clip. An M3 screw from below, through a
// captive nut in the bottom jaw, pushes up on the bed's underside to tighten it. The
// switch is screwed flat to a wall with two M2 x 10 self-tapping screws through its own
// mounting holes, button up.
//
//   mode = "outboard" (default): the switch hangs on the OUTSIDE of the bed edge, its body
//       top flush with the PEI, button 4 mm above it. Low, and nothing over the print area.
//       Needs the nozzle to reach about 8.5 mm past the bed edge.
//   mode = "inboard": the switch stands on the top jaw over the PEI. Always reachable,
//       but the button is ~27 mm above the bed (the terminals need 10 mm below the body).
//
// NOTE: the top jaw grips the PEI sheet too, so loosen the clamp screw to lift the sheet
// (an M3 thumbscrew makes that easy).
// Print in PETG or better: the clamp touches the 60 C bed and PLA creeps.
//
// Design coordinates: the bed edge face is y = 0 (bed toward -y), the PEI top is z = 0,
// x runs along the bed edge, the bracket is centred on x = 0.

mode = "outboard";
part = "bracket";   // "bracket" or "knob" (z_switch_knob.stl)

/* [Clamp screw knob, added 2026-11-29] */
// Presses onto the head of the M3 socket head cap screw (ISO 4762: head 5.5 dia, 3 tall).
// Crush ribs in the pocket bite the knurled head; add a drop of CA glue if it slips.
// The key hole in the bottom still lets a 2.5 mm hex key reach the socket.
knob_d    = 16;     // grip diameter
knob_h    = 8;
head_d    = 5.5;    // screw head diameter (measure yours)
head_h    = 3.0;    // screw head height = pocket depth (head sits flush with the top)
rib_bite  = 0.25;   // how far each crush rib reaches inside head_d / 2
key_hole  = 3.0;    // through hole for the 2.5 mm hex key
flutes    = 8;      // finger scallops round the rim

/* [Measured by the owner 2026-11-28] */
stack_t   = 5.6;    // bed thickness at the edge (aluminium + magnet + PEI steel)
thin_zone = 12;     // ...for this far in; it is 9.5 thick further in
sw_l   = 19.85;     // switch body length (lies along the bed edge)
sw_h   = 10.5;      // switch body height, bottom (terminals) to top (button side)
sw_t   = 6.4;       // switch thickness, through the mounting holes
btn_up = 4.0;       // button above the body, released
btn_dn = 3.0;       // button above the body, fully pressed
hole_d = 2.2;       // switch mounting holes...
hole_pitch = 9.5;   // ...centre to centre, symmetric about the body centre
hole_z = 2.85;      // ...centre height above the body bottom
term_h = 10;        // room under the body for the terminals and wire bends
btn_off = 2.2;      // button centre from the body centre toward the C terminal (estimated from the photo)

/* [Clamp] */
clr    = 0.4;       // clamp opening clearance
w      = 26;        // bracket width along the bed edge
jaw_t  = 2.0;       // top jaw thickness (sits on the PEI)
gap    = 0.3;       // wall clearance to the bed edge
wall   = 5;         // wall the switch screws into (M2 self-tap needs the depth)
bot_t  = 6;         // bottom jaw thickness (holds the captive nut)
bot_d  = 10;        // bottom jaw reach under the bed; must stay inside thin_zone
screw_y = -5;       // clamp screw, in from the bed edge
m2_tap = 1.8;       // M2 self-tapping pilot
m3_hole = 3.4;
m3_nut  = 5.5 + 0.4;
m3_nut_t = 2.4 + 0.4;

$fn = 40;
stack = stack_t + clr;
assert(bot_d < thin_zone - 1, "bottom jaw reaches past the thin edge of the bed");

// switch placement (design coordinates)
out = (mode == "outboard");
sw_y0  = out ? gap + wall : -1 - sw_t;          // switch face nearest the bed
sw_bot = out ? -sw_h : jaw_t + term_h;          // switch body bottom
sw_top = sw_bot + sw_h;
plate_y0 = out ? gap : sw_y0 - wall;            // the wall the switch screws into
top_d  = out ? 8 : -(plate_y0) + 1;             // top jaw reach over the PEI
button_x = btn_off;
button_y = sw_y0 + sw_t / 2;
echo(str("MODE ", mode, ": button top ", sw_top + btn_up, " mm above the PEI released, ",
         sw_top + btn_dn, " pressed. position_endstop starts near ", sw_top + (btn_up + btn_dn) / 2));
echo(str("Button centre: ", button_y, " mm from the bed edge (+ = outside the bed), ",
         button_x, " mm along the edge from the bracket centre, toward the switch's C end"));

module body() {
    // C clamp
    translate([-w / 2, -top_d, 0]) cube([w, top_d + gap + wall, jaw_t]);
    translate([-w / 2, gap, -stack - bot_t]) cube([w, wall, stack + bot_t + jaw_t]);
    translate([-w / 2, -bot_d, -stack - bot_t]) cube([w, bot_d + gap + wall, bot_t]);
    if (!out)   // inboard: a plate standing on the top jaw, the switch on its outer face
        translate([-w / 2, plate_y0, jaw_t]) cube([w, wall, sw_top - 1 - jaw_t]);
}

module cuts() {
    // clamp screw, vertical, through the bottom jaw
    translate([0, screw_y, -stack - bot_t - 1]) cylinder(d = m3_hole, h = bot_t + 2);
    // captive nut: slot from the -x side, 2 mm of jaw below it to take the load
    translate([-w / 2 - 1, screw_y - m3_nut / 2, -stack - bot_t + 2])
        cube([w / 2 + 1 + m3_nut / 2, m3_nut, m3_nut_t]);
    // M2 pilots for the switch, along y into the wall
    for (sx = [-1, 1])
        translate([sx * hole_pitch / 2, sw_y0 + 0.01, sw_bot + hole_z])
            rotate([90, 0, 0]) cylinder(d = m2_tap, h = wall + 0.02);
}

module bracket() { difference() { body(); cuts(); } }

// Switch ghost, for previews only (not exported: % is ignored by STL export).
module switch_ghost() {
    %translate([-sw_l / 2, sw_y0, sw_bot]) cube([sw_l, sw_t, sw_h]);
    %translate([button_x, button_y, sw_top]) cylinder(d = 3.4, h = btn_up);
}

// Knob for the clamp screw. Prints flat, pocket up, no support. The pocket is a bit
// over head_d with 6 thin ribs that crush onto the head as it is pushed in.
module knob() {
    pocket_d = head_d + 0.4;
    rib_w = 0.8;
    difference() {
        cylinder(d = knob_d, h = knob_h, $fn = 96);
        for (i = [0 : flutes - 1])
            rotate([0, 0, i * 360 / flutes])
                translate([knob_d / 2 + 1.2, 0, -1]) cylinder(r = 2.4, h = knob_h + 2);
        // head pocket, open at the top
        translate([0, 0, knob_h - head_h]) cylinder(d = pocket_d, h = head_h + 1, $fn = 64);
        translate([0, 0, -1]) cylinder(d = key_hole, h = knob_h + 2);
        // small chamfers so the edges are kind to fingers and the head starts straight
        translate([0, 0, knob_h - 0.6]) cylinder(d1 = pocket_d, d2 = pocket_d + 1.6, h = 0.61, $fn = 64);
    }
    // crush ribs: reach rib_bite inside the head radius, stop 0.6 below the top lead-in
    for (i = [0 : 5])
        rotate([0, 0, i * 60])
            translate([head_d / 2 - rib_bite, -rib_w / 2, knob_h - head_h])
                cube([pocket_d / 2 - head_d / 2 + rib_bite + 0.01, rib_w, head_h - 0.6]);
}
echo(str("KNOB: ", knob_d, " dia x ", knob_h, " tall, pocket ", head_d + 0.4,
         " with ribs to ", head_d - 2 * rib_bite, " dia"));

// Bracket exported lying on its -x end, so the C profile and the walls print upright with no
// overhangs (only the small M2 and M3 holes bridge).
if (part == "knob") knob();
else rotate([0, -90, 0]) translate([w / 2, 0, 0]) { bracket(); switch_ghost(); }
