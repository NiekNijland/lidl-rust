use time::{Date, Duration, Month, OffsetDateTime, Time, UtcOffset};

/// The calendar date in Europe/Amsterdam for a unix timestamp. Uses the EU summer time rule:
/// CEST from the last Sunday of March 01:00 UTC to the last Sunday of October 01:00 UTC.
pub(crate) fn amsterdam_date(now: i64) -> Date {
    let utc = OffsetDateTime::from_unix_timestamp(now).unwrap_or(OffsetDateTime::UNIX_EPOCH);
    let year = utc.year();
    let summer = match (
        transition(year, Month::March),
        transition(year, Month::October),
    ) {
        (Some(start), Some(end)) => utc >= start && utc < end,
        _ => false,
    };
    let hours = if summer { 2 } else { 1 };

    UtcOffset::from_hms(hours, 0, 0)
        .map_or(utc, |offset| utc.to_offset(offset))
        .date()
}

fn transition(year: i32, month: Month) -> Option<OffsetDateTime> {
    let last = Date::from_calendar_date(year, month, 31).ok()?;
    let sunday = last - Duration::days(i64::from(last.weekday().number_days_from_sunday()));

    Some(sunday.with_time(Time::from_hms(1, 0, 0).ok()?).assume_utc())
}

/// Parses a real calendar date written as `YYYY-MM-DD`.
pub(crate) fn parse_date(value: &str) -> Option<Date> {
    let parts: Vec<&str> = value.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return None;
    };
    let digits = |text: &str, length: usize| {
        text.len() == length && text.bytes().all(|b| b.is_ascii_digit())
    };
    if !(digits(year, 4) && digits(month, 2) && digits(day, 2)) {
        return None;
    }
    let month = Month::try_from(month.parse::<u8>().ok()?).ok()?;

    Date::from_calendar_date(year.parse().ok()?, month, day.parse().ok()?).ok()
}

/// The folder slugs to try for the ISO week of a date: `hah-wk<WW>-<YYYY>`, and for weeks 1 to
/// 9 the unpadded `hah-wk<W>-<YYYY>` after it.
pub(crate) fn week_slugs(day: Date) -> Vec<String> {
    let (year, week, _weekday) = day.to_iso_week_date();
    let mut slugs = vec![format!("hah-wk{week:02}-{year}")];
    if week < 10 {
        slugs.push(format!("hah-wk{week}-{year}"));
    }

    slugs
}

#[cfg(test)]
mod tests {
    use super::{amsterdam_date, parse_date, week_slugs};

    fn slugs(date: &str) -> Vec<String> {
        week_slugs(parse_date(date).unwrap())
    }

    #[test]
    fn it_uses_summer_and_winter_time() {
        assert_eq!(amsterdam_date(1_789_387_200).to_string(), "2026-09-14");
        assert_eq!(amsterdam_date(1_789_423_199).to_string(), "2026-09-14");
        assert_eq!(amsterdam_date(1_789_423_200).to_string(), "2026-09-15");
        assert_eq!(
            amsterdam_date(1_795_564_800 - 3_601).to_string(),
            "2026-11-24"
        );
        assert_eq!(
            amsterdam_date(1_795_564_800 - 3_600).to_string(),
            "2026-11-25"
        );
    }

    #[test]
    fn it_switches_at_the_last_sundays_of_march_and_october() {
        assert_eq!(amsterdam_date(1_774_746_000 - 1).to_string(), "2026-03-29");
        assert_eq!(
            amsterdam_date(1_774_746_000 + 75_599).to_string(),
            "2026-03-29"
        );
        assert_eq!(
            amsterdam_date(1_774_746_000 + 75_600).to_string(),
            "2026-03-30"
        );
        assert_eq!(
            amsterdam_date(1_792_890_000 + 79_199).to_string(),
            "2026-10-25"
        );
        assert_eq!(
            amsterdam_date(1_792_890_000 + 79_200).to_string(),
            "2026-10-26"
        );
    }

    #[test]
    fn it_validates_dates() {
        for ok in ["2026-09-14", "2024-02-29"] {
            assert!(parse_date(ok).is_some(), "{ok}");
        }
        for bad in [
            "2026-9-14",
            "2026-02-30",
            "2025-02-29",
            "2026-13-01",
            "26-09-14",
            "2026-09-14 ",
            "",
            "2026/09/14",
            "2026-09-1a",
            "+026-09-14",
        ] {
            assert!(parse_date(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn it_computes_slugs_from_the_iso_week_and_year() {
        assert_eq!(slugs("2026-12-08"), ["hah-wk50-2026"]);
        assert_eq!(slugs("2026-12-31"), ["hah-wk53-2026"]);
        assert_eq!(slugs("2027-01-01"), ["hah-wk53-2026"]);
        assert_eq!(slugs("2024-12-30"), ["hah-wk01-2025", "hah-wk1-2025"]);
        assert_eq!(slugs("2027-01-04"), ["hah-wk01-2027", "hah-wk1-2027"]);
        assert_eq!(slugs("2027-03-01"), ["hah-wk09-2027", "hah-wk9-2027"]);
        assert_eq!(slugs("2027-03-08"), ["hah-wk10-2027"]);
    }
}
