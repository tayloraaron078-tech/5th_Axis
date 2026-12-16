// Headphone stand for Beats Solo3, printed in 4-axis roof layers (bend4axis roof_x).
//
// Real (as-printed) shape, centred at X150 Y150 like the other roof parts. The saddle's
// top follows the inside of the headband; its underside rises slightly outward so that,
// in roof layers, nothing hangs down (a downward-sloping underside would be an overhang).
//
// Beats Solo3 as measured (owner 2026-12-16): inside width 145 at the cups, inside
// height 100 above that, band pad 25 wide, 185 overall, cups ~70.
//   band inside radius ~76.3 -> saddle radius 72, so the band rests on the crown.
//   cups hang ~20 mm clear of the base with the band on the groove floor (204.5).
//   A 28 x 3.5 groove along the saddle top keeps the band from sliding front/back.
//
// Render:  openscad -o nonplanar/models/headphone_stand.stl headphone_stand.scad

x0 = 150; y0 = 150;          // roof ridge / bed centre

crown   = 208;               // top of the saddle lips (groove floor 3.5 lower)
R       = 72;                // saddle top radius (band inside ~76)
reach   = 56;                // saddle half-span (sharp profile; the tip is rounded by tip_r)
post_hw0 = 14;               // post half-width (X) at the base ...
post_hw1 = 10;               // ... tapering to this under the saddle
depth   = 40;                // post + saddle depth (Y): 28 groove + two 6 mm lips
rise    = 8;                 // saddle underside rises this much outward (deg)
tip_t   = 10;                // saddle thickness at the tip (before rounding)
groove_w = 28;               // band pad is 25
groove_d = 3.5;              // groove depth below the lips, follows the saddle arc
tip_r   = 3.5;               // rounding of the two tip corners
fil_top = 12;                // fillet, post into saddle underside
fil_bot = 15;                // flare, post into base
edge_r  = 2;                 // rounding on every post/saddle edge

base_x = 120; base_y = 92; base_h = 7; base_r = 15; base_ch = 3;

zc = crown - R;                                   // saddle arc centre height
z_tip_top = zc + sqrt(R * R - reach * reach);     // top arc at x = reach
z_tip_bot = z_tip_top - tip_t;                    // underside at x = reach
t8 = tan(rise);
z_root = z_tip_bot - (reach - post_hw1) * t8;     // underside where it meets the post face

function arc(cx, cz, r, a0, a1, n) = [for (i = [0 : n]) let (t = a0 + (a1 - a0) * i / n)
                                     [cx + r * cos(t), cz + r * sin(t)]];

// right half of the (x, z) profile, x measured from the ridge, bottom to top. The tip is
// left square here; the 2D offset pair in profile2d() rounds every convex corner (tip_r).
function right_half() =
    let (
        // post side: straight taper from (post_hw0, base_h + fil_bot) to (post_hw1, fillet start)
        lean = atan((post_hw0 - post_hw1) / (z_root - base_h)),
        // base flare: concave arc tangent to the base top and to the leaning post side
        flare = arc(post_hw0 + fil_bot, base_h + fil_bot, fil_bot, 270, 180 - lean, 16),
        // top fillet: tangent to the (nearly vertical) post side and to the rising underside
        fcx = post_hw1 + fil_top,
        fcz = z_root + fil_top * t8 - fil_top / cos(rise),
        fil = arc(fcx, fcz, fil_top, 180, 90 + rise, 16),
        // square tip, then the top arc back to the crown
        top = [for (i = [0 : 48]) let (x = reach * (1 - i / 48)) [x, zc + sqrt(R * R - x * x)]]
    )
    concat([[post_hw0 + fil_bot + 2, 3], [post_hw0 + fil_bot + 2, base_h]], flare, fil,
           [[reach, z_tip_bot]], top);

function profile() =
    let (r = right_half(),
         l = [for (i = [len(r) - 2 : -1 : 0]) [-r[i][0], r[i][1]]])   // skip the crown point (shared)
    concat(r, l);

module post_and_saddle() {
    translate([x0, y0, 0])
    minkowski() {
        rotate([90, 0, 0])
            linear_extrude(height = depth - 2 * edge_r, center = true)
                offset(delta = -edge_r) offset(r = tip_r) offset(delta = -tip_r) polygon(profile());
        sphere(r = edge_r, $fn = 12);
    }
}

module base() {
    translate([x0, y0, 0])
    hull() for (sx = [-1, 1], sy = [-1, 1])
        translate([sx * (base_x / 2 - base_r), sy * (base_y / 2 - base_r), 0]) {
            cylinder(r = base_r, h = base_h - base_ch, $fn = 48);
            cylinder(r = base_r - base_ch, h = base_h, $fn = 48);
        }
}

// groove along the saddle top: everything outside radius R - groove_d, above the arc centre,
// within |y| < groove_w / 2
module groove() {
    translate([x0, y0, zc])
    rotate([90, 0, 0])
        linear_extrude(height = groove_w, center = true)
            intersection() {
                difference() { circle(r = R + 20, $fn = 180); circle(r = R - groove_d, $fn = 180); }
                translate([-(R + 25), 0]) square([2 * (R + 25), R + 25]);
            }
}

difference() {
    union() {
        base();
        post_and_saddle();
    }
    groove();
}

echo(str("crown ", crown, "  saddle underside at post ", z_root, "  tip top ", z_tip_top,
         "  tip bottom ", z_tip_bot, "  centre thickness ", crown - z_root));
$fn = 32;
