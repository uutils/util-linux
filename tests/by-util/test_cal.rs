// This file is part of the uutils util-linux package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

use regex::Regex;
use uutests::new_ucmd;

#[test]
fn test_invalid_arg() {
    new_ucmd!().arg("--definitely-invalid").fails().code_is(1);
}

#[test]
fn test_invalid_dates() {
    new_ucmd!().args(&["31", "2", "2000"]).fails().code_is(1);
    new_ucmd!().args(&["13", "2000"]).fails().code_is(1);
}

#[test]
fn test_iso_week_numbers() {
    let expected = [
        "     January 2021      \n",
        "   Mo Tu We Th Fr Sa Su\n",
        "53              1  2  3\n",
        " 1  4  5  6  7  8  9 10\n",
        " 2 11 12 13 14 15 16 17\n",
        " 3 18 19 20 21 22 23 24\n",
        " 4 25 26 27 28 29 30 31\n",
        "                       \n",
    ];
    new_ucmd!()
        .args(&["-w", "-m", "1", "2021"])
        .succeeds()
        .stdout_is(expected.join(""));

    let expected = [
        "     January 2015      \n",
        "   Mo Tu We Th Fr Sa Su\n",
        " 1           1  2  3  4\n",
        " 2  5  6  7  8  9 10 11\n",
        " 3 12 13 14 15 16 17 18\n",
        " 4 19 20 21 22 23 24 25\n",
        " 5 26 27 28 29 30 31   \n",
        "                       \n",
    ];
    new_ucmd!()
        .args(&["-w", "-m", "1", "2015"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_us_week_numbers() {
    let expected = [
        "     January 2021      \n",
        "   Su Mo Tu We Th Fr Sa\n",
        " 1                 1  2\n",
        " 2  3  4  5  6  7  8  9\n",
        " 3 10 11 12 13 14 15 16\n",
        " 4 17 18 19 20 21 22 23\n",
        " 5 24 25 26 27 28 29 30\n",
        " 6 31                  \n",
    ];
    new_ucmd!()
        .args(&["-w", "1", "2021"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_julian() {
    let expected = [
        "       December 2000       \n",
        "Sun Mon Tue Wed Thu Fri Sat\n",
        "                    336 337\n",
        "338 339 340 341 342 343 344\n",
        "345 346 347 348 349 350 351\n",
        "352 353 354 355 356 357 358\n",
        "359 360 361 362 363 364 365\n",
        "366                        \n",
    ];
    new_ucmd!()
        .args(&["-j", "12", "2000"])
        .succeeds()
        .stdout_is(expected.join(""));

    let expected = [
        "        February 2024         \n",
        "   Mon Tue Wed Thu Fri Sat Sun\n",
        " 5              32  33  34  35\n",
        " 6  36  37  38  39  40  41  42\n",
        " 7  43  44  45  46  47  48  49\n",
        " 8  50  51  52  53  54  55  56\n",
        " 9  57  58  59  60            \n",
        "                              \n",
    ];
    new_ucmd!()
        .args(&["-j", "-w", "-m", "2", "2024"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_single_month_param() {
    new_ucmd!()
        .args(&["aug"])
        .succeeds()
        .stdout_contains("August");
}

#[test]
fn test_single_year_param() {
    new_ucmd!()
        .args(&["2024"])
        .succeeds()
        .stdout_contains(" 2024 ")
        .stdout_matches(&Regex::new("January +February +March").unwrap())
        .stdout_matches(&Regex::new("October +November +December").unwrap());
}

#[test]
fn test_year_option() {
    new_ucmd!()
        .args(&["-y", "3", "2024"])
        .succeeds()
        .stdout_matches(&Regex::new("January +February +March").unwrap())
        .stdout_matches(&Regex::new("October +November +December").unwrap());
}

#[test]
fn test_three_option() {
    let re = Regex::new("December 2023 +January 2024 +February 2024").unwrap();
    new_ucmd!()
        .args(&["-3", "1", "2024"])
        .succeeds()
        .stdout_matches(&re);

    let re = Regex::new("November 2023 +December 2023 +January 2024").unwrap();
    new_ucmd!()
        .args(&["-3", "12", "2023"])
        .succeeds()
        .stdout_matches(&re);
}

#[test]
fn test_twelve_option() {
    new_ucmd!()
        .args(&["-Y", "15", "3", "2024"])
        .succeeds()
        .stdout_contains("March 2024")
        .stdout_contains("February 2025");
}

#[test]
fn test_zero_months_displays_one() {
    new_ucmd!()
        .args(&["-n", "0", "12", "2023"])
        .succeeds()
        .stdout_contains("Su Mo Tu We Th Fr Sa");
}

#[test]
fn test_color() {
    let expected = [
        "     March 2024     \n",
        "Su Mo Tu We Th Fr Sa\n",
        "                1  2\n",
        " 3  4  5  6  7  8  9\n",
        "10 11 12 13 14 15 16\n",
        "17 18 19 20 21 22 23\n",
        "24 25 26 27 28 29 30\n",
        "31                  \n",
    ];
    new_ucmd!()
        .args(&["--color=never", "15", "3", "2024"])
        .succeeds()
        .stdout_is(expected.join(""));

    let expected = [
        "     March 2024     \n",
        "Su Mo Tu We Th Fr Sa\n",
        "                1  2\n",
        " 3  4  5  6  7  8  9\n",
        "10 11 12 13 14 \x1b[7m15\x1b[0m 16\n",
        "17 18 19 20 21 22 23\n",
        "24 25 26 27 28 29 30\n",
        "31                  \n",
    ];
    new_ucmd!()
        .args(&["--color=always", "15", "3", "2024"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_gregorian_reform_1752() {
    let expected = [
        "   September 1752   \n",
        "Su Mo Tu We Th Fr Sa\n",
        "       1  2 14 15 16\n",
        "17 18 19 20 21 22 23\n",
        "24 25 26 27 28 29 30\n",
        "                    \n",
        "                    \n",
        "                    \n",
    ];
    new_ucmd!()
        .args(&["9", "1752"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_julian_leap_year_before_reform() {
    let expected = [
        "   February 1700    \n",
        "Su Mo Tu We Th Fr Sa\n",
        "             1  2  3\n",
        " 4  5  6  7  8  9 10\n",
        "11 12 13 14 15 16 17\n",
        "18 19 20 21 22 23 24\n",
        "25 26 27 28 29      \n",
        "                    \n",
    ];
    new_ucmd!()
        .args(&["2", "1700"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_day_of_year_across_reform() {
    let expected = [
        "      September 1752       \n",
        "Sun Mon Tue Wed Thu Fri Sat\n",
        "        245 246 258 259 260\n",
        "261 262 263 264 265 266 267\n",
        "268 269 270 271 272 273 274\n",
        "                           \n",
        "                           \n",
        "                           \n",
    ];
    new_ucmd!()
        .args(&["-j", "9", "1752"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_week_numbers_across_reform() {
    let expected = [
        "    September 1752     \n",
        "   Mo Tu We Th Fr Sa Su\n",
        "36     1  2 14 15 16 17\n",
        "37 18 19 20 21 22 23 24\n",
        "38 25 26 27 28 29 30   \n",
        "                       \n",
        "                       \n",
        "                       \n",
    ];
    new_ucmd!()
        .args(&["-w", "-m", "9", "1752"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_month_after_reform_1752() {
    let expected = [
        "   December 1752    \n",
        "Su Mo Tu We Th Fr Sa\n",
        "                1  2\n",
        " 3  4  5  6  7  8  9\n",
        "10 11 12 13 14 15 16\n",
        "17 18 19 20 21 22 23\n",
        "24 25 26 27 28 29 30\n",
        "31                  \n",
    ];
    new_ucmd!()
        .args(&["12", "1752"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_us_week_numbers_across_reform() {
    let expected = [
        "    September 1752     \n",
        "   Su Mo Tu We Th Fr Sa\n",
        "36        1  2 14 15 16\n",
        "37 17 18 19 20 21 22 23\n",
        "38 24 25 26 27 28 29 30\n",
        "                       \n",
        "                       \n",
        "                       \n",
    ];
    new_ucmd!()
        .args(&["-w", "9", "1752"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_first_year() {
    let expected = [
        "    January 0001    \n",
        "Su Mo Tu We Th Fr Sa\n",
        "                   1\n",
        " 2  3  4  5  6  7  8\n",
        " 9 10 11 12 13 14 15\n",
        "16 17 18 19 20 21 22\n",
        "23 24 25 26 27 28 29\n",
        "30 31               \n",
    ];
    new_ucmd!()
        .args(&["1", "1"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_monday_first_julian_leap_year() {
    let expected = [
        "   February 1700    \n",
        "Mo Tu We Th Fr Sa Su\n",
        "          1  2  3  4\n",
        " 5  6  7  8  9 10 11\n",
        "12 13 14 15 16 17 18\n",
        "19 20 21 22 23 24 25\n",
        "26 27 28 29         \n",
        "                    \n",
    ];
    new_ucmd!()
        .args(&["-m", "2", "1700"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_year_view_reform_1752() {
    let expected = [
        "                               1752                               \n",
        "\n",
        "      January                February                March        \n",
        "Su Mo Tu We Th Fr Sa   Su Mo Tu We Th Fr Sa   Su Mo Tu We Th Fr Sa\n",
        "          1  2  3  4                      1    1  2  3  4  5  6  7\n",
        " 5  6  7  8  9 10 11    2  3  4  5  6  7  8    8  9 10 11 12 13 14\n",
        "12 13 14 15 16 17 18    9 10 11 12 13 14 15   15 16 17 18 19 20 21\n",
        "19 20 21 22 23 24 25   16 17 18 19 20 21 22   22 23 24 25 26 27 28\n",
        "26 27 28 29 30 31      23 24 25 26 27 28 29   29 30 31            \n",
        "                                                                  \n",
        "       April                   May                    June        \n",
        "Su Mo Tu We Th Fr Sa   Su Mo Tu We Th Fr Sa   Su Mo Tu We Th Fr Sa\n",
        "          1  2  3  4                   1  2       1  2  3  4  5  6\n",
        " 5  6  7  8  9 10 11    3  4  5  6  7  8  9    7  8  9 10 11 12 13\n",
        "12 13 14 15 16 17 18   10 11 12 13 14 15 16   14 15 16 17 18 19 20\n",
        "19 20 21 22 23 24 25   17 18 19 20 21 22 23   21 22 23 24 25 26 27\n",
        "26 27 28 29 30         24 25 26 27 28 29 30   28 29 30            \n",
        "                       31                                         \n",
        "        July                  August               September      \n",
        "Su Mo Tu We Th Fr Sa   Su Mo Tu We Th Fr Sa   Su Mo Tu We Th Fr Sa\n",
        "          1  2  3  4                      1          1  2 14 15 16\n",
        " 5  6  7  8  9 10 11    2  3  4  5  6  7  8   17 18 19 20 21 22 23\n",
        "12 13 14 15 16 17 18    9 10 11 12 13 14 15   24 25 26 27 28 29 30\n",
        "19 20 21 22 23 24 25   16 17 18 19 20 21 22                       \n",
        "26 27 28 29 30 31      23 24 25 26 27 28 29                       \n",
        "                       30 31                                      \n",
        "      October                November               December      \n",
        "Su Mo Tu We Th Fr Sa   Su Mo Tu We Th Fr Sa   Su Mo Tu We Th Fr Sa\n",
        " 1  2  3  4  5  6  7             1  2  3  4                   1  2\n",
        " 8  9 10 11 12 13 14    5  6  7  8  9 10 11    3  4  5  6  7  8  9\n",
        "15 16 17 18 19 20 21   12 13 14 15 16 17 18   10 11 12 13 14 15 16\n",
        "22 23 24 25 26 27 28   19 20 21 22 23 24 25   17 18 19 20 21 22 23\n",
        "29 30 31               26 27 28 29 30         24 25 26 27 28 29 30\n",
        "                                              31                  \n",
    ];
    new_ucmd!()
        .arg("1752")
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_julian_leap_day_before_reform() {
    let expected = [
        "   February 1700    \n",
        "Su Mo Tu We Th Fr Sa\n",
        "             1  2  3\n",
        " 4  5  6  7  8  9 10\n",
        "11 12 13 14 15 16 17\n",
        "18 19 20 21 22 23 24\n",
        "25 26 27 28 \x1b[7m29\x1b[0m\n",
        "                    \n",
    ];
    new_ucmd!()
        .args(&["--color=always", "29", "2", "1700"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_day_skipped_by_reform_is_not_highlighted() {
    let expected = [
        "   September 1752   \n",
        "Su Mo Tu We Th Fr Sa\n",
        "       1  2 14 15 16\n",
        "17 18 19 20 21 22 23\n",
        "24 25 26 27 28 29 30\n",
        "                    \n",
        "                    \n",
        "                    \n",
    ];
    new_ucmd!()
        .args(&["--color=always", "5", "9", "1752"])
        .succeeds()
        .stdout_is(expected.join(""));
}

#[test]
fn test_invalid_leap_day_after_reform() {
    new_ucmd!()
        .args(&["29", "2", "1900"])
        .fails()
        .code_is(1)
        .stderr_contains("invalid date");
}
