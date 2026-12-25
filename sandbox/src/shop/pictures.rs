//! `--shop <dir> [name parts]`: the shop from set places, the same every run; only those with one of the parts in their names, if
//! any are given, with commas between. Those outside stand where the architect's
//! photographs were taken from, so the two can be laid side by side.

use super::plan::*;
use super::START;
use super::Shop;
use glengine::glam::Vec3;
use glengine::render::Sun;
use glengine::{Context, Game};
use std::path::PathBuf;

/// Frames for the world to come to rest, and frames on each view before its picture.
const SETTLE: usize = 30;
const EACH: usize = 6;

pub struct Pictures {
    dir: PathBuf,
    only: String,
    frame: usize,
    shop: Option<Shop>,
}

/// Each view's name, where it's from and what it looks at.
fn views() -> Vec<(&'static str, Vec3, Vec3)> {
    let aisle = |k: usize| long_run_z(k) + 0.5 * RUN_PITCH;
    vec![
        ("out_corner", Vec3::new(-48.7, 2.0, -69.8), Vec3::new(-22.3, 2.0, -40.2)),
        ("out_bath_road", Vec3::new(-80.0, -1.0, -35.0), Vec3::new(-45.6, 6.0, -19.1)),
        ("out_bath_road_south", Vec3::new(-52.0, -1.5, 70.0), Vec3::new(-33.0, 2.0, 30.0)),
        ("out_high_street", Vec3::new(96.0, 0.5, -38.0), Vec3::new(68.0, 2.5, -33.0)),
        ("out_pavilion", Vec3::new(97.0, 1.2, -40.0), Vec3::new(72.0, 2.5, -19.0)),
        ("sign_pavilion", Vec3::new(88.0, 2.0, -30.0), Vec3::new(71.0, 4.0, -18.0)),
        ("sign_subway", Vec3::new(72.0, 1.7, -50.0), Vec3::new(66.0, 3.0, -37.0)),
        ("out_crown_lane", Vec3::new(21.0, -3.0, -49.0), Vec3::new(45.0, 2.0, -40.0)),
        ("mall_start", START.0, START.1),
        ("mall_doors", Vec3::new(43.4, 1.65, -24.3), Vec3::new(37.0, 1.4, -24.3)),
        ("mall_cafe", Vec3::new(47.0, 1.65, -3.0), Vec3::new(62.0, 1.6, -16.0)),
        ("mall_pavilion", Vec3::new(59.5, 1.65, -3.0), Vec3::new(68.2, 2.2, -14.4)),
        ("mall_south", Vec3::new(50.5, 1.65, 8.6), Vec3::new(43.0, 1.8, 30.0)),
        ("mall_up", Vec3::new(55.0, 1.7, 3.6), Vec3::new(63.0, 3.6, -9.0)),
        ("mall", Vec3::new(69.3, 1.6, -11.0), Vec3::new(59.3, 3.2, -11.0)),
        ("mall_trolleys", Vec3::new(44.5, 1.6, -22.6), Vec3::new(38.8, 0.7, -27.0)),
        ("way_in", Vec3::new(46.6, 1.65, -24.4), Vec3::new(36.0, 1.75, -24.4)),
        ("doorway", Vec3::new(35.0, 1.65, -19.4), Vec3::new(37.2, 0.5, -17.6)),
        ("front", Vec3::new(35.4, 1.65, -24.6), Vec3::new(8.0, 1.2, -18.0)),
        ("tills", Vec3::new(23.6, 1.65, 1.0), Vec3::new(33.0, 1.0, 24.0)),
        ("aisle", Vec3::new(20.6, 1.65, aisle(8)), Vec3::new(-6.0, 1.1, aisle(8))),
        ("aisle_low", Vec3::new(-9.4, 1.65, aisle(2)), Vec3::new(-30.0, 1.1, aisle(2))),
        ("frozen", Vec3::new(20.6, 1.65, aisle(12)), Vec3::new(-6.0, 1.1, aisle(12))),
        ("produce", Vec3::new(21.5, 1.65, -22.4), Vec3::new(-2.0, 0.8, -28.0)),
        ("wing", Vec3::new(21.5, 1.65, 19.6), Vec3::new(11.0, 1.2, 36.0)),
        ("travelator", Vec3::new(28.6, 1.65, -34.6), Vec3::new(8.0, 3.4, -36.4)),
        ("mezzanine", Vec3::new(3.0, MEZZANINE + 1.65, -30.0), Vec3::new(-20.0, MEZZANINE + 1.2, -24.0)),
        ("over_all", Vec3::new(34.0, 5.6, 14.0), Vec3::new(-14.0, 0.0, -10.0)),
        ("car_lobby", Vec3::new(44.6, CAR_PARK[0] + 1.65, 17.0), Vec3::new(40.4, CAR_PARK[0] + 1.5, 0.0)),
        ("car_ramp", Vec3::new(3.5, CAR_PARK[0] + 1.65, 38.0), Vec3::new(3.5, CAR_PARK[0] + 0.5, 12.0)),
        ("car_lower", Vec3::new(24.0, CAR_PARK[1] + 1.65, 4.0), Vec3::new(-6.0, CAR_PARK[1] + 1.2, 0.0)),
        ("car_real", Vec3::new(16.0, CAR_PARK[0] + 1.7, 31.0), Vec3::new(17.0, CAR_PARK[0] + 0.8, 40.5)),
        ("car_entry", Vec3::new(3.5, 0.6, 62.0), Vec3::new(3.5, -2.6, 44.0)),
        ("car_exit", Vec3::new(-17.0, -3.0, -58.0), Vec3::new(-17.0, -4.5, -40.0)),
        ("car_park", Vec3::new(30.0, CAR_PARK[0] + 1.65, 10.0), Vec3::new(0.0, CAR_PARK[0] + 1.2, -10.0)),
        ("ts_mall_6", Vec3::new(58.8, 1.6, 4.0), Vec3::new(57.95, 3.6, -5.96)),
        ("ts_mall_passage", Vec3::new(57.5, 1.65, -23.6), Vec3::new(44.0, 1.9, -26.0)),
        ("ts_mall_fronts", Vec3::new(51.0, 1.65, -21.0), Vec3::new(56.0, 1.9, -27.0)),
        ("ts_mall_cafe", Vec3::new(59.0, 1.65, -13.2), Vec3::new(50.0, 1.5, -5.0)),
        ("ts_mall_well", Vec3::new(44.0, 1.7, -17.5), Vec3::new(40.0, 0.6, -4.0)),
        ("ts_timpson", Vec3::new(43.0, 1.65, 21.0), Vec3::new(36.0, 1.7, 20.8)),
        ("ts_optician", Vec3::new(27.6, 1.65, -11.0), Vec3::new(36.0, 1.7, -11.2)),
        ("ts_lobby_doors", Vec3::new(28.5, CAR_PARK[0] + 1.65, 30.6), Vec3::new(37.0, CAR_PARK[0] + 1.6, 30.0)),
        ("ts_lobby", Vec3::new(42.0, CAR_PARK[0] + 1.65, 27.0), Vec3::new(41.0, CAR_PARK[0] + 1.6, 5.0)),
        ("ts_front_hall", Vec3::new(34.6, 1.65, -23.0), Vec3::new(22.0, 1.2, -30.0)),
        ("ts_front_wall", Vec3::new(31.6, 1.65, 9.4), Vec3::new(36.6, 1.2, 1.0)),
        ("ts_desk", Vec3::new(29.4, 1.65, -26.6), Vec3::new(36.0, 1.5, -33.0)),
        ("ts_bakery", Vec3::new(13.6, 1.65, -28.2), Vec3::new(11.6, 1.3, -33.0)),
        ("ts_ends", Vec3::new(23.8, 1.65, -9.0), Vec3::new(20.0, 1.4, 6.0)),
        ("ts_shelf", Vec3::new(9.0, 1.55, long_run_z(9) + 0.5 * RUN_PITCH + 0.6), Vec3::new(9.4, 1.35, long_run_z(9))),
        ("ts_till", Vec3::new(25.4, 1.65, 4.6), Vec3::new(29.0, 0.9, 8.6)),
        ("ts_self", Vec3::new(30.6, 1.6, -1.4), Vec3::new(29.4, 1.05, -4.4)),
        ("ts_wine", Vec3::new(22.6, 1.65, 33.6), Vec3::new(15.0, 1.7, 41.0)),
        ("ts_clothes", Vec3::new(1.6, MEZZANINE + 1.65, -26.0), Vec3::new(-8.0, MEZZANINE + 1.0, -28.4)),
        ("ts_tower", Vec3::new(-68.0, -1.4, -44.0), Vec3::new(-38.0, 4.4, -28.0)),
        ("ts_corner", Vec3::new(-47.0, -0.7, -65.5), Vec3::new(-24.0, 0.8, -41.5)),
        ("ts_way_out", Vec3::new(-24.0, -4.2, -56.0), Vec3::new(-16.0, -3.6, -39.5)),
        ("ts_way_in", Vec3::new(3.8, -3.2 + 1.5, 52.0), Vec3::new(3.8, -4.2, 30.0)),
        ("ts_ramp_foot", Vec3::new(4.0, CAR_PARK[0] + 1.6, 22.0), Vec3::new(4.0, CAR_PARK[0] + 1.4, 45.0)),
        ("ts_tree", Vec3::new(-49.0, -1.4, 68.0), Vec3::new(-32.0, 0.4, 62.0)),
        ("ts_subway", Vec3::new(84.4, -0.2, -55.0), Vec3::new(68.0, 3.2, -36.0)),
        ("ts_bay", Vec3::new(24.0, -2.6, -51.0), Vec3::new(41.0, 1.8, -39.0)),
        ("ts_staff_doors", Vec3::new(-7.4, 1.65, 12.6), Vec3::new(-9.6, 1.4, 18.0)),
        ("ts_store", Vec3::new(-9.4, 1.65, 19.4), Vec3::new(2.0, 1.0, 27.5)),
        ("ts_store_racks", Vec3::new(-6.0, 1.65, 21.0), Vec3::new(-16.0, 1.2, 28.0)),
        ("ts_hide_freezer", Vec3::new(9.4, 1.65, 23.9), Vec3::new(7.4, 0.5, 26.2)),
        ("ts_hide_cupboard", Vec3::new(33.2, 1.65, 11.6), Vec3::new(36.2, 1.0, 13.3)),
        ("ts_pavilion", Vec3::new(82.0, 1.7, -24.5), Vec3::new(71.0, 3.0, -16.5)),
        // the High Street from the clock to the ring road, where there are photographs from about there to set them beside
        ("hs_square", Vec3::new(93.4, 1.35, -35.0), Vec3::new(108.0, 3.4, -14.0)),
        ("hs_square_back", Vec3::new(103.0, 1.2, -28.0), Vec3::new(72.0, 1.6, -58.0)),
        ("hs_clock", Vec3::new(100.5, 1.2, -29.5), Vec3::new(95.6, 4.2, -20.0)),
        ("hs_old_bank", Vec3::new(88.0, 0.6, -45.5), Vec3::new(106.0, 6.0, -36.5)),
        ("hs_nickolls", Vec3::new(79.0, 0.2, -43.0), Vec3::new(92.0, 4.2, -50.0)),
        ("hs_mitre", Vec3::new(85.0, 0.0, -44.0), Vec3::new(68.0, 2.0, -56.0)),
        ("hs_town_hall", Vec3::new(94.6, 2.0, 86.0), Vec3::new(91.5, 9.0, 40.0)),
        ("hs_010", Vec3::new(110.5, 1.3, -15.6), Vec3::new(140.0, 3.6, 4.0)),
        ("hs_burton", Vec3::new(119.0, 1.35, -8.8), Vec3::new(131.0, 4.2, -11.0)),
        ("hs_talbot", Vec3::new(165.0, 2.2, 23.6), Vec3::new(143.0, 5.0, 13.5)),
        ("hs_080", Vec3::new(168.0, 2.3, 29.6), Vec3::new(188.0, 4.6, 40.0)),
        ("hs_lloyds", Vec3::new(187.0, 2.6, 43.6), Vec3::new(177.0, 5.6, 52.0)),
        ("hs_140", Vec3::new(203.0, 2.9, 60.5), Vec3::new(240.0, 4.4, 92.0)),
        ("hs_post_office", Vec3::new(219.5, 3.1, 80.5), Vec3::new(230.0, 5.6, 76.0)),
        ("hs_200", Vec3::new(262.0, 3.7, 127.6), Vec3::new(238.0, 4.6, 104.0)),
        ("hs_ryemarket", Vec3::new(270.5, 3.8, 132.0), Vec3::new(244.0, 4.6, 148.0)),
        ("hs_230", Vec3::new(262.6, 3.7, 131.4), Vec3::new(288.0, 5.6, 146.0)),
        ("hs_hsbc", Vec3::new(296.0, 4.2, 162.6), Vec3::new(272.0, 5.6, 140.0)),
        ("hs_lion", Vec3::new(303.6, 4.3, 172.0), Vec3::new(320.0, 7.0, 168.0)),
        ("hs_foster", Vec3::new(313.0, 4.6, 184.6), Vec3::new(338.0, 6.6, 184.0)),
        ("hs_330", Vec3::new(326.0, 4.8, 189.6), Vec3::new(356.0, 6.0, 226.0)),
        ("hs_court", Vec3::new(326.0, 4.9, 199.0), Vec3::new(334.0, 6.0, 212.0)),
        ("hs_82", Vec3::new(345.0, 4.9, 201.0), Vec3::new(352.0, 6.0, 197.0)),
        ("hs_lower", Vec3::new(72.0, -0.8, -62.0), Vec3::new(44.0, 1.0, -112.0)),
        ("hs_lower_green", Vec3::new(33.0, -1.6, -112.0), Vec3::new(62.0, -0.5, -132.0)),
        ("hs_coventry", Vec3::new(98.0, 1.0, -40.5), Vec3::new(130.0, 3.0, -52.0)),
        ("hs_market", Vec3::new(103.6, 1.4, -8.0), Vec3::new(96.0, 5.0, 40.0)),
        ("hs_inside", Vec3::new(131.9, 1.6, -11.2), Vec3::new(136.4, 1.2, -16.4)),
        ("hs_window", Vec3::new(153.4, 2.0, 7.4), Vec3::new(158.0, 1.5, 3.0)),
        ("hs_cars", Vec3::new(159.4, 1.9, 17.2), Vec3::new(166.0, 1.3, 24.6)),
        ("hs_far_end", Vec3::new(366.0, 5.2, 224.6), Vec3::new(330.0, 6.4, 193.0)),
        ("hs_roofs", Vec3::new(150.0, 26.0, -26.0), Vec3::new(230.0, 4.0, 82.0)),
        // the architect's photographs 43 and 44, from where they fit
        ("hs_photo_43", Vec3::new(82.2, -0.3, -55.2), Vec3::new(68.0, 0.85, -41.2)),
        ("hs_photo_44", Vec3::new(96.0, 0.66, -41.6), Vec3::new(81.0, 2.4, -28.4)),
        // the ring road and Hagley Road out to Oldswinford, at eye level and from above (with `GLENGINE_SQUARES=all`)
        ("town_corner", Vec3::new(372.0, 5.6, 236.0), Vec3::new(392.0, 5.4, 290.0)),
        ("town_hagley", Vec3::new(396.5, 7.0, 312.0), Vec3::new(410.0, 7.0, 400.0)),
        ("town_union", Vec3::new(424.0, 7.9, 470.0), Vec3::new(462.0, 9.4, 575.0)),
        ("town_field", Vec3::new(478.0, 11.2, 605.0), Vec3::new(532.0, 13.0, 694.0)),
        ("town_fields", Vec3::new(549.0, 14.0, 712.0), Vec3::new(598.0, 17.0, 800.0)),
        ("town_cross_north", Vec3::new(626.0, 21.0, 872.0), Vec3::new(642.0, 21.5, 945.0)),
        ("town_cross_south", Vec3::new(648.0, 22.4, 986.0), Vec3::new(640.0, 21.6, 930.0)),
        ("town_esso", Vec3::new(645.4, 22.2, 960.0), Vec3::new(654.0, 21.8, 1030.0)),
        ("town_past_bird", Vec3::new(653.0, 22.2, 1052.0), Vec3::new(658.0, 21.4, 1110.0)),
        ("town_heath", Vec3::new(566.0, 18.8, 929.0), Vec3::new(640.0, 21.0, 941.0)),
        ("town_glasshouse", Vec3::new(690.0, 22.8, 935.0), Vec3::new(641.0, 21.0, 940.0)),
        ("town_new_road_east", Vec3::new(352.0, 6.4, 279.0), Vec3::new(300.0, 4.6, 290.0)),
        ("town_new_road", Vec3::new(196.0, 2.8, 295.0), Vec3::new(100.0, 0.6, 298.0)),
        ("town_worcester", Vec3::new(128.0, 1.5, 291.0), Vec3::new(98.0, 0.8, 318.0)),
        ("town_bath_bend", Vec3::new(44.0, 0.6, 297.0), Vec3::new(-32.0, -1.0, 240.0)),
        ("town_bath_road", Vec3::new(-37.0, -2.0, 205.0), Vec3::new(-42.0, -1.6, 120.0)),
        ("town_enville", Vec3::new(-65.0, -1.2, -104.0), Vec3::new(-76.0, -5.0, -220.0)),
        ("town_top", Vec3::new(-66.0, -6.6, -278.0), Vec3::new(-26.0, -9.6, -302.0)),
        ("town_hole", Vec3::new(-34.0, -11.4, -322.0), Vec3::new(-30.0, -11.0, -296.0)),
        ("town_st_johns_top", Vec3::new(24.0, -7.6, -296.0), Vec3::new(110.0, -2.6, -230.0)),
        ("town_duke", Vec3::new(156.0, 1.0, -146.0), Vec3::new(215.0, 2.0, -70.0)),
        ("town_birmingham", Vec3::new(252.0, 3.8, -30.0), Vec3::new(330.0, 3.4, -52.0)),
        ("town_st_johns", Vec3::new(262.0, 4.2, 6.0), Vec3::new(340.0, 4.6, 108.0)),
        ("town_dealers", Vec3::new(414.0, 7.0, 398.0), Vec3::new(398.0, 7.0, 470.0)),
        ("town_heath_homes", Vec3::new(330.0, 17.0, 862.0), Vec3::new(250.0, 16.0, 846.0)),
        ("town_union_street", Vec3::new(452.0, 8.0, 566.0), Vec3::new(380.0, 8.0, 505.0)),
        ("town_church_street", Vec3::new(480.0, 10.0, 326.0), Vec3::new(556.0, 16.0, 405.0)),
        ("town_red_hill", Vec3::new(590.0, 19.0, 440.0), Vec3::new(660.0, 19.0, 520.0)),
        ("town_car_park", Vec3::new(528.0, 14.0, 372.0), Vec3::new(506.0, 13.0, 398.0)),
        ("town_west", Vec3::new(-84.0, -4.0, 170.0), Vec3::new(-110.0, -4.0, 210.0)),
        ("town_above_homes", Vec3::new(560.0, 60.0, 330.0), Vec3::new(610.0, 14.0, 440.0)),
        ("town_above_corner", Vec3::new(470.0, 70.0, 350.0), Vec3::new(380.0, 4.0, 255.0)),
        ("town_above_hagley", Vec3::new(330.0, 90.0, 400.0), Vec3::new(450.0, 8.0, 560.0)),
        ("town_above_fields", Vec3::new(640.0, 90.0, 640.0), Vec3::new(560.0, 14.0, 770.0)),
        ("town_above_cross", Vec3::new(740.0, 85.0, 1010.0), Vec3::new(640.0, 20.0, 950.0)),
        ("town_above_top", Vec3::new(60.0, 60.0, -370.0), Vec3::new(-25.0, -10.0, -290.0)),
        ("town_above_st_johns", Vec3::new(330.0, 95.0, -160.0), Vec3::new(210.0, 0.0, -60.0)),
        ("town_above_new_road", Vec3::new(160.0, 90.0, 400.0), Vec3::new(150.0, 0.0, 290.0)),
        ("town_above_bath_road", Vec3::new(-150.0, 90.0, 260.0), Vec3::new(-20.0, -2.0, 200.0)),
        ("town_all", Vec3::new(-420.0, 420.0, 900.0), Vec3::new(260.0, 0.0, 380.0)),
        ("town_straight_down_a", Vec3::new(385.0, 130.0, 279.0), Vec3::new(385.0, 0.0, 278.0)),
        ("town_straight_down_b", Vec3::new(642.0, 130.0, 961.0), Vec3::new(642.0, 0.0, 960.0)),
        ("town_straight_down_c", Vec3::new(-20.0, 130.0, -299.0), Vec3::new(-20.0, 0.0, -300.0)),
        ("town_straight_down_d", Vec3::new(110.0, 130.0, 296.0), Vec3::new(110.0, 0.0, 295.0)),
        // Oldswinford: the Cross, then the Esso and the Express
        ("osw_cross_corner", Vec3::new(642.8, 22.00, 945.9), Vec3::new(656.2, 24.30, 929.5)),
        ("osw_cross_front", Vec3::new(660.9, 22.00, 945.6), Vec3::new(659.3, 24.30, 930.2)),
        ("osw_cross_hagley", Vec3::new(636.5, 21.70, 923.4), Vec3::new(650.9, 23.90, 926.0)),
        ("osw_cross_sign", Vec3::new(654.4, 22.10, 939.2), Vec3::new(653.9, 25.70, 930.7)),
        ("osw_cross_car_park", Vec3::new(659.4, 22.10, 901.0), Vec3::new(657.4, 23.10, 921.3)),
        ("osw_cross_over", Vec3::new(636.4, 37.70, 952.6), Vec3::new(658.7, 22.70, 924.2)),
        ("osw_cross_bar", Vec3::new(657.0, 22.30, 927.5), Vec3::new(662.4, 22.00, 922.9)),
        ("osw_cross_in", Vec3::new(653.8, 22.30, 929.8), Vec3::new(662.8, 21.90, 924.8)),
        ("osw_cross_fire", Vec3::new(663.4, 22.20, 926.8), Vec3::new(667.9, 21.80, 925.1)),
        ("osw_cross_pool", Vec3::new(657.5, 22.30, 922.3), Vec3::new(651.3, 21.60, 920.1)),
        ("osw_cross_bay", Vec3::new(654.4, 22.20, 925.1), Vec3::new(650.0, 21.80, 927.5)),
        ("osw_esso_road", Vec3::new(646.4, 22.03, 964.8), Vec3::new(671.4, 23.33, 991.0)),
        ("osw_esso_across", Vec3::new(645.1, 21.93, 995.0), Vec3::new(679.6, 23.73, 993.4)),
        ("osw_esso_forecourt", Vec3::new(664.3, 22.53, 976.5), Vec3::new(678.4, 23.03, 990.5)),
        ("osw_esso_pumps", Vec3::new(658.8, 22.33, 986.9), Vec3::new(669.8, 22.53, 997.1)),
        ("osw_esso_door", Vec3::new(673.4, 22.78, 978.3), Vec3::new(682.4, 22.63, 984.7)),
        ("osw_esso_south", Vec3::new(665.0, 22.23, 1012.5), Vec3::new(675.5, 23.53, 992.7)),
        ("osw_esso_over", Vec3::new(637.8, 43.33, 971.4), Vec3::new(676.6, 21.33, 993.6)),
        ("osw_express_in", Vec3::new(680.8, 22.93, 984.1), Vec3::new(687.1, 22.43, 992.8)),
        ("osw_express_counter", Vec3::new(689.5, 22.93, 986.2), Vec3::new(685.8, 22.53, 982.4)),
        ("osw_express_window", Vec3::new(682.6, 22.93, 990.7), Vec3::new(679.3, 22.43, 984.9)),
        ("osw_express_fridges", Vec3::new(689.9, 22.93, 985.6), Vec3::new(692.3, 22.43, 999.5)),
        ("osw_express_end", Vec3::new(681.6, 22.93, 988.2), Vec3::new(685.7, 22.63, 1001.8)),
        ("osw_express_store", Vec3::new(689.3, 22.93, 1002.3), Vec3::new(691.6, 22.33, 1007.1)),
        ("osw_express_office", Vec3::new(685.0, 22.93, 1007.6), Vec3::new(681.0, 22.23, 1004.6)),
        // both sides of it a piece at a time, square on from across the road
        ("front_ne_012", Vec3::new(114.5, 3.3, -10.4), Vec3::new(120.4, 4.7, -19.3)),
        ("front_ne_031", Vec3::new(128.8, 3.6, 1.3), Vec3::new(135.6, 5.0, -6.9)),
        ("front_ne_050", Vec3::new(143.5, 4.0, 13.4), Vec3::new(150.2, 5.4, 5.2)),
        ("front_ne_069", Vec3::new(157.8, 4.3, 25.6), Vec3::new(164.9, 5.7, 17.7)),
        ("front_ne_088", Vec3::new(171.9, 4.6, 38.3), Vec3::new(179.0, 6.0, 30.4)),
        ("front_ne_107", Vec3::new(185.8, 5.0, 51.1), Vec3::new(193.1, 6.4, 43.4)),
        ("front_ne_126", Vec3::new(199.3, 5.3, 64.2), Vec3::new(206.9, 6.7, 56.8)),
        ("front_ne_145", Vec3::new(212.5, 5.6, 77.8), Vec3::new(220.1, 7.0, 70.4)),
        ("front_ne_164", Vec3::new(225.8, 5.9, 91.4), Vec3::new(233.4, 7.3, 84.0)),
        ("front_ne_183", Vec3::new(238.0, 6.2, 105.6), Vec3::new(246.1, 7.6, 98.7)),
        ("front_ne_202", Vec3::new(250.5, 6.5, 120.0), Vec3::new(258.5, 7.9, 113.0)),
        ("front_ne_221", Vec3::new(263.0, 6.8, 134.3), Vec3::new(271.0, 8.2, 127.3)),
        ("front_ne_240", Vec3::new(276.4, 7.1, 148.1), Vec3::new(284.0, 8.5, 140.7)),
        ("front_ne_259", Vec3::new(289.8, 7.4, 161.8), Vec3::new(297.1, 8.8, 154.2)),
        ("front_ne_278", Vec3::new(303.4, 7.7, 175.0), Vec3::new(310.8, 9.1, 167.4)),
        ("front_ne_297", Vec3::new(317.1, 7.8, 188.2), Vec3::new(324.4, 9.2, 180.6)),
        ("front_ne_316", Vec3::new(332.4, 7.8, 200.4), Vec3::new(338.8, 9.2, 191.9)),
        ("front_ne_335", Vec3::new(346.4, 7.8, 212.1), Vec3::new(354.0, 9.2, 204.7)),
        ("front_sw_012", Vec3::new(119.6, 3.4, -18.1), Vec3::new(113.8, 4.8, -9.3)),
        ("front_sw_031", Vec3::new(134.7, 3.8, -5.8), Vec3::new(127.9, 5.2, 2.3)),
        ("front_sw_050", Vec3::new(149.3, 4.1, 6.3), Vec3::new(142.6, 5.5, 14.5)),
        ("front_sw_069", Vec3::new(163.9, 4.5, 18.8), Vec3::new(156.9, 5.9, 26.7)),
        ("front_sw_088", Vec3::new(178.1, 4.8, 31.4), Vec3::new(171.0, 6.2, 39.3)),
        ("front_sw_107", Vec3::new(192.1, 5.1, 44.4), Vec3::new(184.9, 6.5, 52.1)),
        ("front_sw_126", Vec3::new(205.9, 5.4, 57.8), Vec3::new(198.3, 6.8, 65.2)),
        ("front_sw_145", Vec3::new(219.1, 5.8, 71.4), Vec3::new(211.5, 7.2, 78.8)),
        ("front_sw_164", Vec3::new(232.4, 6.1, 85.0), Vec3::new(224.8, 7.5, 92.4)),
        ("front_sw_183", Vec3::new(245.0, 6.4, 99.6), Vec3::new(237.0, 7.8, 106.5)),
        ("front_sw_202", Vec3::new(257.4, 6.7, 113.9), Vec3::new(249.4, 8.1, 120.9)),
        ("front_sw_221", Vec3::new(269.9, 7.0, 128.3), Vec3::new(261.9, 8.4, 135.2)),
        ("front_sw_240", Vec3::new(283.0, 7.3, 141.7), Vec3::new(275.4, 8.7, 149.1)),
        ("front_sw_259", Vec3::new(296.1, 7.6, 155.2), Vec3::new(288.8, 9.0, 162.8)),
        ("front_sw_278", Vec3::new(309.8, 7.8, 168.4), Vec3::new(302.4, 9.2, 176.0)),
        ("front_sw_297", Vec3::new(323.5, 7.8, 181.6), Vec3::new(316.1, 9.2, 189.2)),
        ("front_sw_316", Vec3::new(337.9, 7.8, 193.0), Vec3::new(331.5, 9.2, 201.5)),
        ("front_sw_335", Vec3::new(353.0, 7.8, 205.7), Vec3::new(345.4, 9.2, 213.1)),
    ]
}

/// How wide the architect's lens was for each of the outside views, top to bottom in degrees (fitted by eye); the rest
/// use the game's.
fn fov_of(name: &str) -> f32 {
    match name {
        "out_corner" => 47.0,
        "out_bath_road" => 50.0,
        "out_bath_road_south" => 50.0,
        "out_high_street" => 50.0,
        "out_pavilion" => 50.0,
        "out_crown_lane" => 50.0,
        "mall" => 66.0,
        "ts_mall_6" => 51.0,
        "sign_pavilion" | "sign_subway" => 60.0,
        "ts_tower" | "ts_corner" | "ts_tree" | "ts_subway" | "ts_bay" | "ts_way_out" => 50.0,
        "hs_photo_43" | "hs_photo_44" => 52.5,
        _ if name.starts_with("front_") => 78.0,
        _ if name.starts_with("hs_") || name.starts_with("town_") || name.starts_with("osw_") && !["express", "cross_bar", "cross_in", "cross_fire", "cross_pool", "cross_bay"].iter().any(|room| name.contains(room)) => 58.0,
        _ => 70.0,
    }
}

/// Where the sun was for each of them: the way to it. Each photograph was taken with the faces it shows lit, which the
/// game's one sun doesn't do for every side of the building.
fn sun_of(name: &str) -> Vec3 {
    match name {
        "out_corner" | "ts_corner" | "ts_way_out" => Vec3::new(-0.5, 0.55, -0.65),
        "out_bath_road" | "out_bath_road_south" | "ts_tower" | "ts_tree" => Vec3::new(-0.75, 0.5, 0.2),
        "out_high_street" | "ts_subway" | "ts_pavilion" => Vec3::new(0.6, 0.5, -0.6),
        "out_pavilion" => Vec3::new(0.5, 0.55, 0.6),
        "out_crown_lane" | "ts_bay" => Vec3::new(-0.5, 0.5, -0.7),
        // round from the south: down one side of the street and across the other
        // in the afternoon, when what looks out on Hagley Road from the east side is lit
        _ if name.starts_with("osw_") => Vec3::new(-0.6, 0.62, 0.5),
        _ if name.starts_with("hs_") || name.starts_with("town_") => Vec3::new(0.35, 0.8, 0.55),
        _ if name.starts_with("front_ne") => Vec3::new(-0.35, 0.7, 0.6),
        _ if name.starts_with("front_sw") => Vec3::new(0.35, 0.7, -0.6),
        _ => Sun::default().direction,
    }
    .normalize()
}

impl Pictures {
    pub fn new(dir: PathBuf, only: Option<String>) -> Self {
        Self { dir, only: only.unwrap_or_default(), frame: 0, shop: None }
    }
}

impl Game for Pictures {
    fn hidden(&self) -> bool {
        std::env::var_os("GLENGINE_SHOW").is_none()
    }

    fn start(&mut self, ctx: &mut Context) {
        ctx.repeat(1, 1);
        let start = std::time::Instant::now();
        self.shop = Some(super::build(ctx));
        println!("built in {:.2} s: {} bodies, {} objects", start.elapsed().as_secs_f32(), ctx.world.bodies().count(), ctx.objects.len());
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        if let Some(shop) = &mut self.shop {
            shop.update(ctx, dt, None);
        }
        let views: Vec<_> = views().into_iter().filter(|view| self.only.split(',').any(|part| view.0.contains(part))).collect();
        let since = self.frame.saturating_sub(SETTLE);
        self.frame += 1;
        let Some(&(name, eye, target)) = views.get(since / EACH) else {
            println!("{}", ctx.timings.report());
            return ctx.quit();
        };
        // out in the town, from the height of somebody's eyes over the ground there is
        let high = |name: &str| ["above", "all", "straight"].iter().any(|over| name.contains(over));
        let eye = if name.starts_with("town_") && !high(name) { eye.with_y(super::outside::ground::surface(eye.x, eye.z) + 1.65) } else { eye };
        if since.is_multiple_of(EACH) {
            // everything there's to be seen near it, before it's looked at
            ctx.bring(eye, 170.0);
        }
        crate::look_at(ctx, eye, target);
        ctx.camera.fov_y = fov_of(name).to_radians();
        ctx.sun.direction = sun_of(name);
        if self.frame > SETTLE && since % EACH == EACH - 1 {
            ctx.renderer.screenshot(self.dir.join(format!("{name}.bmp")));
        }
    }
}
