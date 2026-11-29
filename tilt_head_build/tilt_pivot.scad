// CR-10S Pro tilt head - belt-reduced pivot for the Bambu X1E hotend
// Draft 2, 2026-11-26 (draft 1 kept as tilt_pivot_draft1.scad). NOT printed or test-fitted.
// Plate geometry from the user's SolidWorks model (plate.STEP, 2026-11-26).
//
// How it works: the motor on the Micro Swiss plate (filament guides cut off) drives a 20T GT2
// pulley. An OPEN piece of GT2 belt runs down to a printed sector (rotor); each belt end is
// clamped on the rotor, so no closed loop is needed. The rotor turns on two 608 bearings on a
// fixed M8 bolt in the bracket. The hotend cradle bolts to the rotor's front and is a separate
// part, so another hotend can be swapped in later.
// Draft 2 bracket: bolts to the plate's 6 threaded M3 holes (4 on the plate + 2 on the bump),
// NOT to the motor screws, so the motor keeps its own flush countersunk screws.
// Belt tension: every bracket hole is a vertical slot; slide the bracket down, tighten.
//
// Coordinates: origin = motor shaft centre on the plate's FRONT face. X right, Z up (seen from
// the front). "d" = depth in front of the plate face (world Y = -d).

part = "assembly"; // [assembly, bracket, rotor, cap, cradle, duct]
B = 0;             // preview tilt (deg); + = nozzle swings toward +X

/* [Plate and motor] (from plate.STEP unless noted) */
pivot_drop = 80;      // motor shaft -> pivot centre
plate_t = 3.15;
plate_bottom_z = -69; // shaft 69 above the bottom edge
plate_top_z = 21;     // plate is 90 tall
plate_right_x = 21;   // shaft 21 from the right edge (CAD; tape measure said 20)
shaft_out = 20;       // measured: shaft length in front of the plate face (current extruder motor)
                      // 2026-11-26: tilt motor = a FLSun stepper; its press-fit 20T pulley was moved
                      // out to 17.65 mm (tooth centre from the motor face) = belt_d + plate_t
// threaded M3 holes the bracket uses: [x, z]
plate_holes = [[-20.5, -29.5], [-14, -37], [-36, -34.55], [-36, -64.3]];
bump_holes  = [[-2.01, -47.01], [12.01, -47.01]];
bump_r = 3; bump_h = 3.55;   // the bump: 20 x 6 stadium, 3.55 proud of the plate face
ecc_x = -2; ecc_z = -63;     // eccentric nut (measured; sits 2.5 BEHIND the face, so no clash)

/* [Bracket] */
bracket_t = 9;        // thickness; sits entirely behind the belt
hole_r_pad = 6;       // material around each screw hole
boss_r = 15;          // bracket material around the pivot
slot_travel = 4;      // belt-tension adjustment
bump_clear = 0.4;
// Belt-tension jack screw: M3x12 threaded UP through the bracket from below, its tip pushing on
// the UNDERSIDE of the plate's bump. Fit the belt with the bracket at the TOP of its slots
// (6 screws snug, not tight), turn this screw in with a 2.5 mm hex key up the channel from the
// bracket's bottom edge: it pushes the bracket DOWN (away from the motor) = tighter belt. Then
// tighten the 6 screws. (Draft 2a had it on top of the bump, which LOOSENED the belt.)
jack_x = 12.5; jack_dd = 2.5;  // under the bump (its rounded right end is still flat here), clear of the M8 head
jack_pilot = 2.5; jack_thread = 7; jack_head_d = 6.2;
jack_exit_z = -86;             // bottom of the key/head channel
m3_clear = 3.4; m3_pilot = 2.8;
head_cb = 3.3;        // M3 socket-head recess depth (plate holes: use M3x8; bump holes: M3x10)
m8_clear = 8.4; m8_head_af = 13; m8_head_h = 5.3; head_recess = 5.6;
nub_d = 11; nub_h = 1;   // nub touches only the 608 inner race

/* [Rotor / belt] */
brg_od = 22; brg_w = 7; brg_n = 2; brg_fit = 0.15;   // 608-2RS (8 x 22 x 7)
hub_od = 28;
washer_t = 1.6; nyloc_h = 8; nut_pocket_d = 18;       // M8 washer (OD 16) + M8 nyloc
rotor_gap = 0.5;      // bracket face -> rotor back (the nub keeps them apart)
// 2026-11-26: CLOSED belt loop (2GT, 6 mm, 260 mm = 130 T) on a printed 76 T toothed rim.
// The open belt + S-channel anchors pulled out by hand, so they are gone. No belt ends, and
// the tilt range is no longer limited by the belt. The jack screw sets the tension.
rotor_teeth = 76;
belt_loop = 260;      // closed loop pitch length (mm)
gt2_pld = 0.254;      // GT2 pitch line -> tooth tip
gt2_tooth_h = 0.75;   // belt tooth height = rim groove depth
gt2_groove_r = 0.6;   // groove bottom radius (belt tooth 0.555 + printing clearance)
flange_h = 1.5; wall = 1.5; groove_w = 7;
pulley_pitch_r = 6.366; // 20T GT2
pulley_front = 4.5;   // pulley teeth centre -> pulley front end (typical 16 mm set-screw pulley)
mount_angles = [0, 180, 225, 315];   // 2026-11-26: top two moved down; the Bowden holder blocked them.
                      // Screw the cradle to the rotor BEFORE fitting the hotend.
mount_r = 13.5; insert_d = 4.0; insert_depth = 6;   // 2026-11-26: was 12.5 (walls bulged)
insert_lead_d = 4.5; insert_lead_h = 1;   // 2026-11-26 owner: easier to start the inserts straight
flange_r = 19.5;      // rotor front boss (was 15.5: only 1.0 mm outside the inserts)
cradle_r = 19.5;

/* [Cradle] */
cradle_t = 6; counterbore_d = 6.2; counterbore_h = 3.2; hs_clear = 1;
bolt_clear_d = 11;    // centre hole for the M8 bolt tip

/* [Bowden holder] (on the cradle, above the X1E tab) */
// The X1E inlet is a plain 2 mm hole, flush on the tab top, on the nozzle axis. The 4 mm PTFE
// is guided straight down and butts on the tab top; an M10x1 push-fit coupling threads into
// the top and locks it. Push the tube down until it stops, THEN let the collet grip.
ptfe_bore = 4.25;     // 4 mm OD PTFE, sliding fit
m10_pilot = 9.2;      // M10x1 coupling self-threads into this (PETG/ASA)
m10_depth = 7;
guide_len = 4;        // MINIMUM plain PTFE guide below the thread (grows to keep the top flat)
holder_r = 8.5;
holder_gap = 0.2;     // holder underside -> tab top

/* [X1E hotend] (measured) */
tab_len = 12; tab_th = 7.5; tab_h = 7;   // 2026-11-26: length is 12 (front -> fan side), not 18
hole_pitch = 7;
hole1_from_end = 2.5;    // measured: 1 mm edge to hole edge
noz_from_end = 6;        // measured: inlet/nozzle centred between the screw holes = tab centre
hole_up = 0;             // measured 2026-11-26: hole centre 3.5 below the tab top = centred (tab 7 tall)
tab_off = 1.75;          // tab right edge 7 from heatsink right edge -> nozzle is 1.75 off the
                         // heatsink centre; the short side faces the plate
tab_top_to_tip = 44.65;  // measured overall height (tab top -> nozzle tip)
tab_screw_pilot = 2.6;   // M3 self-tapping into the cradle (the tab's 3 mm holes are clearance)
heatsink_w = 25; heatsink_d = 16; heatsink_h = 18.5;   // heatsink runs 2 past the tab each end
fan_s = 25.3; fan_t = 10;   // fan on the BACK of the heatsink (+X side here)
sock_x = 13.8; sock_y = 14.8; sock_h = 19.5; tip_out = 2.5;
tab_z = 0;               // tab-hole height relative to the pivot (0 = shortest arm)

/* [Part-cooling blower] (CR-10S Pro stock PB04020MS4, measured 2026-11-27) */
// Mounted IN FRONT of the hotend, outlet DOWN, intake facing forward. A front duct keeps its
// nose on the tilt axis, so tilting does not drop it toward the print (a side duct would).
// Front view (intake toward you): ears at top-left, top-right, bottom-right; outlet on the
// bottom edge, starting 1.3 from the left. Ears are flush with the BACK face.
blower_s = 40; blower_t = 20;       // 40 x 40 incl. ears, 20 thick
blower_hole = 3.5; blower_hole_in = 2.5;   // ear holes 35 c-c -> 2.5 in from the box edges
outlet_w = 26.5; outlet_t = 17.5; outlet_from_edge = 1.3;   // inside of the outlet
blower_bottom = -21;     // outlet face height (pivot coords); lower = gentler duct overhang
duct_plate_t = 3;        // plate between the arms and the blower back
duct_wall = 1.2;         // 3 perimeters at 0.4
blower_gap = 0.5;        // heatsink front -> duct plate back
plug_h = 4; plug_clear = 0.15;   // U-shaped plug that slides into the outlet
nose_w = 12;             // nose inner width (kept narrow: tilt clearance)
nose_z = -35;            // nose inner floor; outer floor is duct_wall lower
nose_depth = 5;          // nose cavity front-to-back (inner)
nose_slot_h = 5;         // jet slot in the nose BACK wall, blowing back at the nozzle
// 2026-11-27 owner: the two thin arms were too skinny for heat-sets (and the left one broke
// through in the slicer). Replaced by one block grown forward off the Bowden holder.
blk_z0 = 8;              // block underside (the neck to the holder runs from holder_z0)
blk_top_pad = 4.5;       // block top above the ear centres
blk_side_pad = 4.5;      // block ends past the ear centres
coupling_r = 7;          // M10 push-fit hex across corners / 2 (14 mm assumed - measure)
coupling_gap = 1;        // block back face -> coupling (the coupling now sits above the flat top anyway)

$fn = 64;

// ---------------------------------------------------------------- derived
pivot_z = -pivot_drop;
pitch_r = rotor_teeth * 2 / (2 * PI);
rim_r = pitch_r - gt2_pld;                      // tooth tip radius
ratio = rotor_teeth / 20;
tan_ang = asin((pitch_r - pulley_pitch_r) / pivot_drop);
// closed-loop pitch length at centre distance C
function loop_len(C) = let(a = asin((pitch_r - pulley_pitch_r) / C))
    2 * C * cos(a) + (PI + 2 * a * PI / 180) * pitch_r + (PI - 2 * a * PI / 180) * pulley_pitch_r;
brg_d0 = bracket_t + nub_h;
brg_d1 = brg_d0 + brg_n * brg_w;
rot_d0 = bracket_t + rotor_gap;
disc_d1 = brg_d1 + 0.5;
groove_d0 = rot_d0 + wall;
groove_d1 = groove_d0 + groove_w;
belt_d = (groove_d0 + groove_d1) / 2;
rot_d1 = brg_d1 + washer_t + nyloc_h + 0.9;
cradle_d0 = rot_d1;
cradle_d1 = cradle_d0 + cradle_t;
hs_r = max(heatsink_w, fan_s) / 2;
noz_d = cradle_d1 + hs_clear + hs_r - tab_off;
hs_d = noz_d + tab_off;                         // heatsink / fan centre depth
tab_d0 = noz_d - tab_th / 2;
tab_d1 = tab_d0 + tab_th;
tab_x0 = -noz_from_end;
tab_top = tab_z - hole_up + tab_h / 2;
tip_z = tab_top - tab_top_to_tip;     // pivot coordinates
holder_z0 = tab_top + holder_gap;
lug_reach = rim_r + flange_h;   // rotor's outer radius
bolt_len = brg_d1 + washer_t + nyloc_h + 1.5 - head_recess;   // under-head length
pulley_tip_d = belt_d + pulley_front;
plate_d0 = hs_d + hs_r + blower_gap;            // duct plate back face (= arm ends)
blower_d0 = plate_d0 + duct_plate_t;            // blower back face
out_d0 = blower_d0 + (blower_t - outlet_t) / 2; out_d1 = out_d0 + outlet_t;
blower_x0 = -(outlet_from_edge + outlet_w / 2); // outlet centred on the nozzle
blower_top = blower_bottom + blower_s;
blower_ears = [[blower_x0 + blower_hole_in, blower_top - blower_hole_in],
               [blower_x0 + blower_s - blower_hole_in, blower_top - blower_hole_in],
               [blower_x0 + blower_s - blower_hole_in, blower_bottom + blower_hole_in]];
arm_end = [blower_ears[0], blower_ears[1]];     // the two top ears screw through the plate into the block
blk_d0 = noz_d + coupling_r + coupling_gap;     // block back face (clears the M10 coupling)
blk_x0 = arm_end[0][0] - blk_side_pad; blk_x1 = arm_end[1][0] + blk_side_pad;
blk_z1 = arm_end[0][1] + blk_top_pad;
// 2026-11-27 owner: holder top flush with the block top (a 6.3 deep recess left no room to
// tighten the fitting). The extra height goes into a longer PTFE guide below the thread.
holder_z1 = max(holder_z0 + guide_len + m10_depth, blk_z1);
pocket_bot = bump_holes[0][1] - bump_r - slot_travel / 2 - bump_clear;   // bump pocket floor
jack_tz = pocket_bot - jack_thread;   // bottom of the threaded part; head channel below it

echo(str("Reduction ", ratio, ":1  ->  [manual_stepper tilt] rotation_distance: ", 360 / ratio));
echo(str("Tilt per microstep (1/16): ", 360 / 3200 / ratio, " deg = ",
         2 * PI * (-tip_z) / 3200 / ratio, " mm at the nozzle"));
echo(str("Pivot -> nozzle tip (arm): ", -tip_z, " mm"));
echo(str("Nozzle tip ", -(pivot_z + tip_z - plate_bottom_z), " mm below the plate's bottom edge, ",
         noz_d, " mm in front of the plate face"));
echo(str("Belt plane (pulley tooth centre): ", belt_d, " mm in front of the plate face = ",
         belt_d + plate_t, " mm from the motor face; pulley front end at ", pulley_tip_d,
         " (shaft ends at ", shaft_out, ")"));
echo(str("Belt loop needed: ", loop_len(pivot_drop - slot_travel / 2), " (bracket top) / ",
         loop_len(pivot_drop), " (mid) / ", loop_len(pivot_drop + slot_travel / 2), " (bottom); buying ", belt_loop));
echo(str("Pivot bolt: M8 x ", ceil(bolt_len), " (cut the M8x50) + washer + nyloc"));

nose_dz = nose_z - duct_wall - tip_z;           // nose underside above the nozzle tip at B=0
echo(str("Blower: duct plate ", plate_d0, "-", blower_d0, " in front of the plate face; nose underside ",
         nose_dz, " above the tip, ", nose_dz * cos(20) - (nose_w / 2 + duct_wall) * sin(20), " at 20 deg tilt"));
echo(str("Blower screws: 2 x M3x10 through the top ears + duct plate into heat-set inserts in the block (block ",
         blk_x1 - blk_x0, " wide x ", blk_z1 - blk_z0, " tall x ", plate_d0 - blk_d0, " deep)"));
assert(nose_dz * cos(20) - (nose_w / 2 + duct_wall) * sin(20) >= 1.5, "Duct nose would reach the print at 20 deg tilt");
assert(plate_d0 - blk_d0 >= insert_depth + 0.5, "Block too shallow for the heat-set inserts");
assert(blk_z1 - arm_end[0][1] - insert_lead_d / 2 >= 2, "Too little block above the inserts");
// printed plate-down, the duct's inner ceiling overhangs: keep it at or under ~45 deg
assert(blower_bottom - nose_z <= (out_d1 - plug_clear - duct_wall) - (plate_d0 + duct_wall + nose_depth) + 0.5,
       "Duct ceiling steeper than 45 deg when printed");

assert(jack_thread >= 5, "Jack screw has too little thread in the bracket");
// tip must reach from the floor to slot_travel past it while the head stays below the thread
assert(12 - jack_thread >= slot_travel + bump_clear, "M3x12 jack screw too short for the slot travel");
assert(jack_x - jack_head_d / 2 >= (m8_head_af / cos(30) + 0.4) / 2 + 1.2, "Jack channel too close to the M8 head recess");
assert(abs(jack_x - (bump_holes[0][0] + bump_holes[1][0]) / 2) <= (bump_holes[1][0] - bump_holes[0][0]) / 2 + bump_r - 1.5,
       "Jack screw is not under the bump's flat bottom");
// the loop must go on slack with the bracket at the top of its slots, and tension before the bottom
assert(loop_len(pivot_drop - slot_travel / 2) < belt_loop - 0.5 &&
       loop_len(pivot_drop + slot_travel / 2) > belt_loop + 0.5, "Belt loop length is outside the slot range");
assert(mount_r - insert_lead_d / 2 - nut_pocket_d / 2 >= 2, "Inner wall at the inserts under 2 mm");
assert(flange_r - mount_r - insert_lead_d / 2 >= 3, "Outer wall at the inserts under 3 mm");
assert(cradle_r - mount_r - counterbore_d / 2 >= 2.5, "Cradle wall at the counterbores under 2.5 mm");
assert(groove_d1 <= disc_d1 - wall + 0.01, "Belt groove too wide for the rotor");
assert(groove_d0 - flange_h >= bracket_t + 0.5, "Rotor rubs the bracket");
assert(pulley_tip_d <= shaft_out + 0.5, "Pulley would hang off the end of the motor shaft");
assert(bracket_t - head_recess >= 3, "Too little plastic under the M8 head");
assert(hs_d - hs_r >= cradle_d1 + 0.5, "Heatsink/fan hits the cradle plate");
assert(-tip_z > lug_reach + 5, "Rotor would hang lower than the nozzle at B=0");
assert(pivot_z + pitch_r + flange_h + slot_travel / 2 < bump_holes[0][1] - bump_r,
       "Rotor top reaches the bump");

// ---------------------------------------------------------------- helpers
module dslab(d0, d1) translate([0, -d0, 0]) rotate([90, 0, 0]) linear_extrude(d1 - d0) children();
module dcyl(dia, d0, d1, x = 0, z = 0, fn = 0)
    translate([x, -d0, z]) rotate([90, 0, 0]) cylinder(d = dia, h = d1 - d0, $fn = fn > 0 ? fn : $fn);
module vslot(p, d) hull() for (o = [-1, 1]) translate([p[0], p[1] + o * slot_travel / 2]) circle(d = d);

function uvec(c) = [cos(c), sin(c)];
function tvec(c, dir) = dir * [-sin(c), cos(c)];

// ---------------------------------------------------------------- bracket (fixed)
// Bracket shown at mid-slot. Its holes are slots, so it can sit +-2 mm from here.
module bracket2d() {
    hull() {
        for (p = concat(plate_holes, bump_holes)) translate(p) circle(r = hole_r_pad);
        translate([0, pivot_z]) circle(r = boss_r);
        for (z = [jack_tz, jack_exit_z + 3]) translate([jack_x, z]) circle(r = jack_head_d / 2 + 2);   // wall round the channel
    }
}
module bracket() {
    difference() {
        union() {
            dslab(0, bracket_t) bracket2d();
            dcyl(nub_d, bracket_t - 0.01, bracket_t + nub_h, 0, pivot_z);
        }
        for (p = concat(plate_holes, bump_holes)) dslab(-1, bracket_t + 1) vslot(p, m3_clear);
        // recess the plate-hole screw heads: the belt passes over them
        for (p = plate_holes) dslab(bracket_t - head_cb, bracket_t + 1) vslot(p, 6.2);
        // jack screw: threaded pilot under the bump pocket, head + hex-key channel below it
        translate([jack_x, -jack_dd, jack_tz - 1]) cylinder(d = jack_pilot, h = jack_thread + 2);
        translate([jack_x, -jack_dd, jack_exit_z - 20]) cylinder(d = jack_head_d, h = jack_tz - jack_exit_z + 20);
        // pocket for the bump (lengthened by the slot travel)
        dslab(-1, bump_h + bump_clear) offset(r = bump_clear)
            hull() for (p = bump_holes) vslot(p, 2 * bump_r);
        dcyl(m8_clear, -1, bracket_t + nub_h + 1, 0, pivot_z);
        dcyl(m8_head_af / cos(30) + 0.4, -1, head_recess, 0, pivot_z, 6);
    }
}

// ---------------------------------------------------------------- rotor (pivot coordinates)
function pol(r, a) = [r * cos(a), r * sin(a)];
module sector2d(r0, r1, a0, a1) {
    lo = min(a0, a1); hi = max(a0, a1); n = max(2, ceil((hi - lo) / 2));
    polygon(concat([for (i = [0 : n]) pol(r1, lo + (hi - lo) * i / n)],
                   [for (i = [n : -1 : 0]) pol(r0, lo + (hi - lo) * i / n)]));
}
// toothed rim for the GT2 loop: rotor_teeth grooves cut into the tip circle
module gt2_rim2d() {
    difference() {
        circle(r = rim_r, $fn = rotor_teeth * 4);
        for (i = [0 : rotor_teeth - 1]) rotate(i * 360 / rotor_teeth) hull() {
            translate([rim_r - gt2_tooth_h + gt2_groove_r, 0]) circle(r = gt2_groove_r, $fn = 24);
            translate([rim_r + 0.2, 0]) square([0.4, 2 * gt2_groove_r + 0.3], center = true);   // flared mouth
        }
    }
}
module rotor() {
    difference() {
        union() {
            dcyl(hub_od, rot_d0, rot_d1);
            dcyl(2 * (rim_r + flange_h), rot_d0, disc_d1);
            dcyl(2 * flange_r, disc_d1 - 0.01, rot_d1);
        }
        dslab(groove_d0, groove_d1) difference() { circle(r = rim_r + flange_h + 1); gt2_rim2d(); }
        dcyl(brg_od + brg_fit, rot_d0 - 1, brg_d1);
        dcyl(nut_pocket_d, brg_d1 - 0.01, rot_d1 + 1);
        for (a = mount_angles)
            dcyl(insert_d, rot_d1 - insert_depth, rot_d1 + 1, mount_r * cos(a), mount_r * sin(a));
        for (a = mount_angles)   // lead-in: insert base is 4.25, so 4.5 for the first 1 mm
            dcyl(insert_lead_d, rot_d1 - insert_lead_h, rot_d1 + 1, mount_r * cos(a), mount_r * sin(a));
    }
}

// ---------------------------------------------------------------- cradle (pivot coordinates)
module cradle() {
    difference() {
        union() {
            dcyl(2 * cradle_r, cradle_d0, cradle_d1);
            dslab(cradle_d1 - 0.01, tab_d0)
                translate([tab_x0 - 1.5, tab_z - hole_up - tab_h / 2]) square([tab_len + 3, tab_h + 2]);
            // Bowden holder: bridges from the cradle block over the tab top
            hull() {
                translate([0, -noz_d, holder_z0]) cylinder(r = holder_r, h = holder_z1 - holder_z0);
                translate([-holder_r, -(cradle_d1 + 1), holder_z0]) cube([2 * holder_r, 1.01, holder_z1 - holder_z0]);
            }
            // blower block: a neck grows the holder forward (below the coupling), and a
            // bar across both top ears takes the duct plate (above the hotend)
            hull() {
                translate([0, -noz_d, holder_z0]) cylinder(r = holder_r, h = holder_z1 - holder_z0);
                translate([-holder_r, -plate_d0, holder_z0]) cube([2 * holder_r, 1, holder_z1 - holder_z0]);
            }
            translate([blk_x0, -plate_d0, blk_z0]) cube([blk_x1 - blk_x0, plate_d0 - blk_d0, blk_z1 - blk_z0]);
            // 45 deg gussets under the bar ends (printed disc-down, d is up): no support needed
            for (s = [-1, 1]) let(xe = s < 0 ? blk_x0 : blk_x1, run = abs(xe) - holder_r) hull() {
                translate([min(xe, s * holder_r), -plate_d0, blk_z0]) cube([abs(xe - s * holder_r), plate_d0 - blk_d0, blk_z1 - blk_z0]);
                translate([s * holder_r - (s < 0 ? 0.01 : 0), -blk_d0, blk_z0])
                    cube([0.01, min(run, blk_d0 - cradle_d1 + 0.01), blk_z1 - blk_z0]);   // down toward the disc
            }
        }
        for (p = arm_end) {   // M3 heat-set inserts in the block
            dcyl(insert_d, plate_d0 - insert_depth, plate_d0 + 1, p[0], p[1]);
            dcyl(insert_lead_d, plate_d0 - insert_lead_h, plate_d0 + 1, p[0], p[1]);
        }
        translate([0, -noz_d, holder_z0 - 1]) cylinder(d = ptfe_bore, h = holder_z1 - holder_z0 + 2);
        translate([0, -noz_d, holder_z1 - m10_depth]) cylinder(d = m10_pilot, h = m10_depth + 1);
        dcyl(bolt_clear_d, cradle_d0 - 1, cradle_d0 + 3);   // M8 bolt tip
        for (a = mount_angles) {
            dcyl(m3_clear, cradle_d0 - 1, cradle_d1 + 1, mount_r * cos(a), mount_r * sin(a));
            dcyl(counterbore_d, cradle_d1 - counterbore_h, cradle_d1 + 1, mount_r * cos(a), mount_r * sin(a));
        }
        for (i = [0, 1])
            dcyl(tab_screw_pilot, tab_d0 - 9, tab_d0 + 1, tab_x0 + hole1_from_end + i * hole_pitch, tab_z);
    }
}

// ---------------------------------------------------------------- blower duct (pivot coordinates)
// One part: plate (sits between the arm ends and the blower back) + plug + duct + nose.
// Prints on the plate's back face, no support: the duct's inner ceiling stays near 45 deg.
// Fit: hotend in first (the plate covers its tab screws), then the duct plate on the arms,
// then slide the blower DOWN onto the plug and screw the two top ears.
// sec(): thin horizontal rectangle, half-width w about x=0, depth d0..d1, at height z
module sec(w, d0, d1, z) translate([-w, -d1, z]) cube([2 * w, d1 - d0, 0.01]);
module duct() {
    w = duct_wall;
    ow = outlet_w / 2;
    n_d0 = plate_d0 + w; n_d1 = n_d0 + nose_depth;    // nose (inner)
    b_d1 = (out_d1 - plug_clear - w + n_d1) / 2;   // mid section front (inner): even ceiling slope
    z_b = (blower_bottom + nose_z) / 2;
    intersection() {
        difference() {
            union() {
                dslab(plate_d0, blower_d0)   // plate under the blower; runs 5 below it to fuse with the duct
                    translate([blower_x0, blower_bottom - 5]) square([blower_s, blower_s + 5]);
                hull() { sec(ow + w, out_d0 - w, out_d1 + w, blower_bottom - 0.01);
                         sec(9 + w, plate_d0, b_d1 + w, z_b); }
                hull() { sec(9 + w, plate_d0, b_d1 + w, z_b);
                         sec(nose_w / 2 + w, plate_d0, n_d1 + w, nose_z - w); }
                // U-shaped plug (no back wall: the blower's own wall is there)
                difference() {
                    translate([-(ow - plug_clear), -(out_d1 - plug_clear), blower_bottom - 0.01])
                        cube([2 * (ow - plug_clear), outlet_t - plug_clear, plug_h]);
                    translate([-(ow - plug_clear - w), -(out_d1 - plug_clear - w), blower_bottom - 1])
                        cube([2 * (ow - plug_clear - w), outlet_t, plug_h + 2]);
                }
            }
            hull() { sec(ow - plug_clear - w, out_d0, out_d1 - plug_clear - w, blower_bottom + 0.5);
                     sec(9, n_d0, b_d1, z_b); }
            hull() { sec(9, n_d0, b_d1, z_b); sec(nose_w / 2, n_d0, n_d1, nose_z); }
            // jet slot through the nose back wall: the 45 deg ceiling turns the flow back and
            // down, under the sock toward the nozzle tip (floor stays closed)
            translate([-nose_w / 2, -(n_d0 + 1), nose_z]) cube([nose_w, w + 2, nose_slot_h]);
            for (p = arm_end) dcyl(m3_clear, plate_d0 - 1, blower_d0 + 1, p[0], p[1]);
        }
        translate([-100, -200, -100]) cube([200, 200 - plate_d0, 200]);   // keep d >= plate_d0 (print bed)
    }
}

// ---------------------------------------------------------------- reference ghosts
module blower_ghost() difference() {
    translate([blower_x0, -(blower_d0 + blower_t), blower_bottom]) cube([blower_s, blower_t, blower_s]);
    translate([blower_x0 + outlet_from_edge, -out_d1, blower_bottom - 1]) cube([outlet_w, outlet_t, 6]);
    for (p = blower_ears) dcyl(blower_hole, blower_d0 - 1, blower_d0 + blower_t + 1, p[0], p[1]);
}
module x1e_ghost() {
    tb = tab_z - hole_up - tab_h / 2;
    difference() {
        translate([tab_x0, -tab_d1, tb]) cube([tab_len, tab_th, tab_h]);
        for (i = [0, 1]) dcyl(3, tab_d0 - 1, tab_d1 + 1, tab_x0 + hole1_from_end + i * hole_pitch, tab_z);
    }
    translate([-heatsink_d / 2, -(hs_d + heatsink_w / 2), tb - heatsink_h]) cube([heatsink_d, heatsink_w, heatsink_h]);
    translate([heatsink_d / 2, -(hs_d + fan_s / 2), tb - fan_s]) cube([fan_t, fan_s, fan_s]);
    translate([-sock_x / 2, -(noz_d + sock_y / 2), tip_z + tip_out]) cube([sock_x, sock_y, sock_h]);
    translate([0, -noz_d, tip_z]) cylinder(d1 = 0.8, d2 = 5, h = tip_out);
}
module plate_ghost() {
    dslab(-plate_t, 0) polygon([[plate_right_x, plate_bottom_z], [plate_right_x, plate_top_z],
        [-21, plate_top_z], [-21, -26], [-39, -26], [-39, plate_bottom_z]]);
    dslab(0, bump_h) hull() for (p = bump_holes) translate(p) circle(r = bump_r);
    translate([-21, plate_t, -21]) cube([42, 40, 42]);    // motor behind the plate
    dcyl(8, -2.5, -0.5, ecc_x, ecc_z);                     // eccentric nut (recessed)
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
        color("Tomato") cradle();
        color("DimGray") x1e_ghost();
        color("Khaki") duct();
        %blower_ghost();
    }
    color("Black") belt_ghost();
    %plate_ghost();
}

if (part == "assembly") assembly();
if (part == "bracket") rotate([-90, 0, 0]) bracket();          // back face down
if (part == "jackview") {   // close-up: bracket, bump, and the M3x12 jack screw in place
    color("SteelBlue") bracket();
    color("Silver") dslab(0, bump_h) hull() for (p = bump_holes) translate(p) circle(r = bump_r);
    color("Gold") translate([jack_x, -jack_dd, bump_holes[0][1] - bump_r]) mirror([0, 0, 1]) {
        cylinder(d = 3, h = 12);                          // tip touching the bump's underside
        translate([0, 0, 12]) cylinder(d = 5.5, h = 3);   // head down in the channel
    }
}
if (part == "rotor") translate([0, 0, -rot_d0]) rotate([-90, 0, 0]) rotor();
if (part == "cradle") translate([0, 0, -cradle_d0]) rotate([-90, 0, 0]) cradle();
if (part == "duct") translate([0, 0, -plate_d0]) rotate([-90, 0, 0]) duct();   // plate back face down

// NOT IN THIS DRAFT (next iteration, once the basics fit):
//  - probe mount on the cradle (probe tip must reach further from the pivot than the rotor
//    rim, ~lug_reach + margin, so it is the lowest point at the deploy angle)
//  - tilt endstop switch + flag, and a hard stop a few degrees past it
