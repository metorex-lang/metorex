// The calendar arithmetic behind Time, which the C library carries out so a
// local time follows the zone rules the operating system holds.

use crate::error::MetorexError;
use crate::lexer::Position;
use crate::object::Object;
use crate::object::{OptionView, View};
use crate::vm::VirtualMachine;
use crate::vm::errors::method_argument_error;
use std::ffi::CStr;

unsafe extern "C" {
    /// Re-reads the TZ setting, which a program that changed it needs before
    /// the next local-time call.
    fn tzset();
}

thread_local! {
    /// One frozen String for each zone name a breakdown has read, shared by
    /// every time read in that zone.
    static ZONE_NAMES: std::cell::RefCell<std::collections::HashMap<String, Object>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The frozen String a breakdown names the zone `named` by.
fn zone_name(named: &str) -> Object {
    ZONE_NAMES.with(|names| {
        if let Some(held) = names.borrow().get(named) {
            return held.clone();
        }
        let text = crate::object::StringValue::with_encoding(named, "US-ASCII");
        text.freeze();
        let held = Object::String(std::rc::Rc::new(text));
        names.borrow_mut().insert(named.to_string(), held.clone());
        held
    })
}

/// Days from 1970-01-01 to the given calendar date, which holds for any year
/// rather than only the span the C library covers.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let shifted = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146097 + day_of_era - 719468
}

/// The calendar date a day count since 1970-01-01 stands for.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146096
    } / 146097;
    let day_of_era = shifted - era * 146097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_position = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_position + 2) / 5 + 1;
    let month = if month_position < 10 {
        month_position + 3
    } else {
        month_position - 9
    };
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// The calendar fields of a UTC second count, worked out directly so a year
/// outside the C library's range still reads.
fn utc_breakdown(seconds: i64) -> [i64; 8] {
    let days = seconds.div_euclid(86400);
    let within = seconds.rem_euclid(86400);
    let (year, month, day) = civil_from_days(days);
    let weekday = (days + 4).rem_euclid(7);
    let day_of_year = days - days_from_civil(year, 1, 1) + 1;
    [
        year,
        month,
        day,
        within / 3600,
        within % 3600 / 60,
        within % 60,
        weekday,
        day_of_year,
    ]
}

/// A zeroed `tm`, which the C calls fill in.
fn empty_tm() -> libc::tm {
    libc::tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 0,
        tm_mon: 0,
        tm_year: 0,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
        tm_gmtoff: 0,
        tm_zone: std::ptr::null_mut(),
    }
}

/// The calendar fields a second count stands for, either in UTC or in the
/// zone the operating system reports.
fn broken_down(seconds: i64, utc: bool) -> (libc::tm, String) {
    let stamp = seconds as libc::time_t;
    let mut parts = empty_tm();
    unsafe {
        tzset();
        if utc {
            libc::gmtime_r(&stamp, &mut parts);
        } else {
            libc::localtime_r(&stamp, &mut parts);
        }
    }
    let zone = if parts.tm_zone.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(parts.tm_zone) }
            .to_string_lossy()
            .into_owned()
    };
    (parts, zone)
}

/// The whole seconds a set of calendar fields stands for.
fn assembled(fields: [i64; 6], utc: bool, daylight: i64) -> i64 {
    let [year, month, day, hour, minute, second] = fields;
    let mut parts = empty_tm();
    parts.tm_year = (year - 1900) as libc::c_int;
    parts.tm_mon = (month - 1) as libc::c_int;
    parts.tm_mday = day as libc::c_int;
    parts.tm_hour = hour as libc::c_int;
    parts.tm_min = minute as libc::c_int;
    parts.tm_sec = second as libc::c_int;
    parts.tm_isdst = -1;
    if utc {
        return days_from_civil(year, month, day) * 86400 + hour * 3600 + minute * 60 + second;
    }
    unsafe {
        tzset();
        // The flag picks between the two readings of an hour the clock
        // passes twice, and is not heard for any other hour. Without one
        // the later reading is taken.
        if let Some((earlier, later)) = repeated_readings(&parts) {
            return if daylight == 1 { earlier } else { later };
        }
        let made = libc::mktime(&mut parts) as i64;
        if made != -1 {
            return made;
        }
        // A date older than the C library reads is counted from the calendar
        // itself, with the offset the zone holds at that moment taken off.
        let plain = days_from_civil(year, month, day) * 86400 + hour * 3600 + minute * 60 + second;
        let stamp = plain as libc::time_t;
        let mut local = empty_tm();
        libc::localtime_r(&stamp, &mut local);
        plain - local.tm_gmtoff
    }
}

/// The earliest and latest instants the wall clock shows local calendar
/// `parts` at, or None when it shows them once. A zone moves its clock by
/// whole half hours, at most three hours at a time, so the instants are
/// found among those that many half hours either side of one `mktime` gives.
unsafe fn repeated_readings(parts: &libc::tm) -> Option<(i64, i64)> {
    let mut tried = *parts;
    let made = unsafe { libc::mktime(&mut tried) };
    if made == -1 {
        return None;
    }
    let shows_parts = |instant: i64| -> bool {
        let stamp = instant as libc::time_t;
        let mut read = empty_tm();
        unsafe { libc::localtime_r(&stamp, &mut read) };
        (
            read.tm_year,
            read.tm_mon,
            read.tm_mday,
            read.tm_hour,
            read.tm_min,
        ) == (
            parts.tm_year,
            parts.tm_mon,
            parts.tm_mday,
            parts.tm_hour,
            parts.tm_min,
        )
    };
    let readings: Vec<i64> = (-6..=6)
        .map(|half_hours| made as i64 + half_hours * 1800)
        .filter(|&instant| shows_parts(instant))
        .collect();
    let earlier = *readings.iter().min()?;
    let later = *readings.iter().max()?;
    (earlier != later).then_some((earlier, later))
}

impl VirtualMachine {
    /// The class-level calendar helpers Time is built on. Everything else
    /// about Time is written in Ruby against these.
    pub(crate) fn call_time_class_methods(
        &mut self,
        method_name: &str,
        arguments: &[Object],
        position: Position,
    ) -> Result<Option<Object>, MetorexError> {
        match method_name {
            // The seconds and nanoseconds since the epoch, right now.
            "__now__" => {
                let since = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default();
                Ok(Some(Object::array(vec![
                    Object::Int(since.as_secs() as i64),
                    Object::Int(since.subsec_nanos() as i64),
                ])))
            }
            // The calendar fields a second count stands for: year, month,
            // day, hour, minute, second, weekday, day of the year, whether
            // daylight saving is in force, the offset from UTC, and the
            // zone's name.
            "__breakdown__" => {
                let (seconds, utc) = two_arguments(method_name, arguments, position)?;
                if utc {
                    let fields = utc_breakdown(seconds);
                    return Ok(Some(Object::array(vec![
                        Object::Int(fields[0]),
                        Object::Int(fields[1]),
                        Object::Int(fields[2]),
                        Object::Int(fields[3]),
                        Object::Int(fields[4]),
                        Object::Int(fields[5]),
                        Object::Int(fields[6]),
                        Object::Int(fields[7]),
                        Object::Bool(false),
                        Object::Int(0),
                        zone_name("UTC"),
                    ])));
                }
                let (parts, zone) = broken_down(seconds, utc);
                Ok(Some(Object::array(vec![
                    Object::Int(parts.tm_year as i64 + 1900),
                    Object::Int(parts.tm_mon as i64 + 1),
                    Object::Int(parts.tm_mday as i64),
                    Object::Int(parts.tm_hour as i64),
                    Object::Int(parts.tm_min as i64),
                    Object::Int(parts.tm_sec as i64),
                    Object::Int(parts.tm_wday as i64),
                    Object::Int(parts.tm_yday as i64 + 1),
                    Object::Bool(parts.tm_isdst > 0),
                    Object::Int(parts.tm_gmtoff),
                    zone_name(&zone),
                ])))
            }
            // What the zone the program runs in says of a second count: how
            // far it stands from UTC, whether daylight saving is in force,
            // and the zone's name.
            "__zone_reading__" => {
                let Some(View::Int(seconds)) = arguments.first().view() else {
                    return Ok(None);
                };
                let (parts, zone) = broken_down(seconds, false);
                Ok(Some(Object::array(vec![
                    Object::Int(parts.tm_gmtoff),
                    Object::Bool(parts.tm_isdst > 0),
                    zone_name(&zone),
                ])))
            }
            // The whole seconds a set of calendar fields stands for.
            "__assemble__" => {
                if !(7..=8).contains(&arguments.len()) {
                    return Err(method_argument_error(
                        method_name,
                        7,
                        arguments.len(),
                        position,
                    ));
                }
                let mut fields = [0i64; 6];
                for (slot, argument) in fields.iter_mut().zip(arguments.iter()) {
                    let View::Int(value) = argument.view() else {
                        return Ok(None);
                    };
                    *slot = value;
                }
                let utc = matches!(arguments[6].view(), View::Bool(true));
                // The daylight-saving flag tells the two readings of an hour
                // that the clock goes through twice apart. Nothing said about
                // it leaves the choice to the zone.
                let daylight = match arguments.get(7).view() {
                    Some(View::Bool(true)) => 1,
                    Some(View::Bool(false)) => 0,
                    _ => -1,
                };
                Ok(Some(Object::Int(assembled(fields, utc, daylight))))
            }
            // The seconds and nanoseconds a written UTC time names, with the
            // zone written after it, or nil for any other shape.
            "__written_utc__" => {
                let Some(View::String(written)) = arguments.first().view() else {
                    return Ok(None);
                };
                let read = written_utc(&written.bytes());
                Ok(Some(read.map_or(
                    Object::Nil,
                    |(seconds, nanoseconds, zone)| {
                        Object::array(vec![
                            Object::Int(seconds),
                            Object::Int(nanoseconds),
                            zone.map_or(Object::Nil, Object::string),
                        ])
                    },
                )))
            }
            // A strftime template of plain numeric directives filled in from
            // calendar fields, nanoseconds, and an offset from UTC in seconds,
            // or nil for any other.
            "__plain_format__" => {
                let fields = match arguments.get(1).view() {
                    Some(View::Array(fields)) => calendar_fields(&fields.borrow()),
                    _ => None,
                };
                let (Some(View::String(template)), Some(fields)) =
                    (arguments.first().view(), fields)
                else {
                    return Ok(None);
                };
                let nanoseconds = match arguments.get(2).view() {
                    Some(View::Int(value)) => Some(value),
                    _ => None,
                };
                let offset = match arguments.get(3).view() {
                    Some(View::Int(value)) => Some(value),
                    _ => None,
                };
                let written = plain_format(&template.bytes(), fields, nanoseconds, offset);
                Ok(Some(written.map_or(Object::Nil, |written| {
                    Object::String(std::rc::Rc::new(template.in_this_encoding(written)))
                })))
            }
            // The rendering a strftime template asks for, without any of the
            // fields Ruby adds on top of the C library's.
            "__format__" => {
                if arguments.len() != 3 {
                    return Err(method_argument_error(
                        method_name,
                        3,
                        arguments.len(),
                        position,
                    ));
                }
                let (View::String(template), View::Int(seconds)) =
                    (arguments[0].view(), arguments[1].view())
                else {
                    return Ok(None);
                };
                let utc = matches!(arguments[2].view(), View::Bool(true));
                Ok(Some(Object::string(formatted(
                    &template.as_str(),
                    seconds,
                    utc,
                ))))
            }
            _ => Ok(None),
        }
    }
}

/// The number the ASCII digits `digits` spell, or None when any is not one.
fn digits_value(digits: &[u8]) -> Option<i64> {
    digits.iter().try_fold(0i64, |total, byte| {
        byte.is_ascii_digit()
            .then(|| total * 10 + i64::from(byte - b'0'))
    })
}

/// The seconds since the epoch, the nanoseconds, and the zone written after
/// them, that `YYYY-MM-DD HH:MM:SS[.fraction][ ][Z|UTC]` names read in UTC.
/// Fields outside a day's range, more than nine places of fraction, and any
/// other zone answer None.
fn written_utc(written: &[u8]) -> Option<(i64, i64, Option<&'static str>)> {
    if written.len() < 19
        || written[4] != b'-'
        || written[7] != b'-'
        || !matches!(written[10], b' ' | b'T')
        || written[13] != b':'
        || written[16] != b':'
    {
        return None;
    }
    let year = digits_value(&written[0..4])?;
    let month = digits_value(&written[5..7])?;
    let day = digits_value(&written[8..10])?;
    let hour = digits_value(&written[11..13])?;
    let minute = digits_value(&written[14..16])?;
    let second = digits_value(&written[17..19])?;
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let mut rest = &written[19..];
    let mut nanoseconds = 0;
    if let Some(after_point) = rest.strip_prefix(b".") {
        let places = after_point
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if places == 0 || places > 9 {
            return None;
        }
        nanoseconds = digits_value(&after_point[..places])? * 10i64.pow(9 - places as u32);
        rest = &after_point[places..];
    }
    let rest = rest.strip_prefix(b" ").unwrap_or(rest);
    let zone = match rest {
        b"" if written.last() != Some(&b' ') => None,
        b"Z" => Some("Z"),
        b"UTC" => Some("UTC"),
        _ => return None,
    };
    let seconds = days_from_civil(year, month, day) * 86400 + hour * 3600 + minute * 60 + second;
    Some((seconds, nanoseconds, zone))
}

/// The year, month, day, hour, minute, and second at the front of a
/// calendar breakdown, or None when any of them is not an Integer.
fn calendar_fields(held: &[Object]) -> Option<[i64; 6]> {
    let mut fields = [0; 6];
    for (slot, field) in fields.iter_mut().zip(held) {
        let View::Int(value) = field.view() else {
            return None;
        };
        *slot = value;
    }
    (held.len() >= 6).then_some(fields)
}

/// `template` with `%Y`, `%m`, `%d`, `%H`, `%M`, `%S`, `%F`, `%T`, `%%`, `%N`
/// or `%L` with a width of up to nine, and `%z`, `%:z`, or `%::z` filled in
/// from calendar `fields`, `nanoseconds`, and an `offset` from UTC in
/// seconds. None for any other directive, a flag, a year outside 0..=9999, a
/// fraction or offset not given, or text past ASCII.
fn plain_format(
    template: &[u8],
    fields: [i64; 6],
    nanoseconds: Option<i64>,
    offset: Option<i64>,
) -> Option<String> {
    let [year, month, day, hour, minute, second] = fields;
    if !template.is_ascii() || !(0..=9999).contains(&year) {
        return None;
    }
    let mut written = String::with_capacity(template.len() + 16);
    let mut at = 0;
    while at < template.len() {
        let byte = template[at];
        at += 1;
        if byte != b'%' {
            written.push(byte as char);
            continue;
        }
        let colons = template[at..]
            .iter()
            .take_while(|held| **held == b':')
            .count();
        if colons > 0 {
            if colons > 2 || template.get(at + colons) != Some(&b'z') {
                return None;
            }
            at += colons + 1;
            written.push_str(&offset_text(offset?, colons));
            continue;
        }
        let width = template.get(at).filter(|held| held.is_ascii_digit());
        let places = width.map(|held| u32::from(held - b'0'));
        at += usize::from(width.is_some());
        let letter = *template.get(at)?;
        at += 1;
        let number = match (letter, places) {
            (b'Y', None) => {
                written.push_str(&format!("{year:04}"));
                continue;
            }
            (b'm', None) => month,
            (b'd', None) => day,
            (b'H', None) => hour,
            (b'M', None) => minute,
            (b'S', None) => second,
            (b'F', None) => {
                written.push_str(&format!("{year:04}-{month:02}-{day:02}"));
                continue;
            }
            (b'T', None) => {
                written.push_str(&format!("{hour:02}:{minute:02}:{second:02}"));
                continue;
            }
            (b'z', None) => {
                written.push_str(&offset_text(offset?, 0));
                continue;
            }
            (b'%', None) => {
                written.push('%');
                continue;
            }
            (b'N' | b'L', _) => {
                let places = places.unwrap_or(if letter == b'N' { 9 } else { 3 });
                if !(1..=9).contains(&places) {
                    return None;
                }
                let scaled = nanoseconds? / 10i64.pow(9 - places);
                written.push_str(&format!("{scaled:0width$}", width = places as usize));
                continue;
            }
            _ => return None,
        };
        written.push_str(&format!("{number:02}"));
    }
    Some(written)
}

/// An offset from UTC in seconds written as `+hhmm`, `+hh:mm`, or
/// `+hh:mm:ss` for no colons, one, or two.
fn offset_text(offset: i64, colons: usize) -> String {
    let sign = if offset < 0 { '-' } else { '+' };
    let total = offset.unsigned_abs();
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    match colons {
        0 => format!("{sign}{hours:02}{minutes:02}"),
        1 => format!("{sign}{hours:02}:{minutes:02}"),
        _ => format!("{sign}{hours:02}:{minutes:02}:{seconds:02}"),
    }
}

/// The two arguments the breakdown takes: a second count and whether it is
/// read in UTC.
fn two_arguments(
    method_name: &str,
    arguments: &[Object],
    position: Position,
) -> Result<(i64, bool), MetorexError> {
    if arguments.len() != 2 {
        return Err(method_argument_error(
            method_name,
            2,
            arguments.len(),
            position,
        ));
    }
    let seconds = match arguments[0].view() {
        View::Int(value) => value,
        View::Float(value) => value as i64,
        _ => 0,
    };
    Ok((seconds, matches!(arguments[1].view(), View::Bool(true))))
}

/// What the C library's `strftime` makes of a template.
fn formatted(template: &str, seconds: i64, utc: bool) -> String {
    let (parts, _) = broken_down(seconds, utc);
    let Ok(pattern) = std::ffi::CString::new(template) else {
        return String::new();
    };
    let mut room = template.len().max(32) * 8 + 64;
    loop {
        let mut buffer = vec![0u8; room];
        let written = unsafe {
            libc::strftime(
                buffer.as_mut_ptr() as *mut libc::c_char,
                room,
                pattern.as_ptr(),
                &parts,
            )
        };
        if written > 0 || template.is_empty() {
            buffer.truncate(written);
            return String::from_utf8_lossy(&buffer).into_owned();
        }
        if room > 1 << 20 {
            return String::new();
        }
        room *= 4;
    }
}
