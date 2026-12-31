//! The units that can be changed into each other.

use crate::fold::fold;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Length,
    Area,
    Volume,
    Mass,
    Temperature,
    Speed,
    Time,
    Data,
    Energy,
    Power,
    Pressure,
}

#[derive(Debug)]
pub(crate) struct Unit {
    pub(crate) kind: Kind,
    /// How it is written in a result.
    pub(crate) sign: &'static str,
    /// What else people type for it.
    names: &'static str,
    /// How many of the first unit of its kind it is.
    is: f64,
    /// What is added after that.
    more: f64,
    /// What it becomes if nobody says into what.
    pub(crate) other: &'static str,
}

const fn unit(kind: Kind, sign: &'static str, is: f64, other: &'static str, names: &'static str) -> Unit {
    Unit { kind, sign, names, is, more: 0.0, other }
}

use Kind::{Area, Data, Energy, Length, Mass, Power, Pressure, Speed, Temperature, Time, Volume};

const MILE: f64 = 1609.344;
const FOOT: f64 = 0.3048;
const POUND: f64 = 0.453_592_37;
const KIBI: f64 = 1024.0;

/// The names are apart by `|`. Accents and large letters do not count in them.
const ALL: [Unit; 78] = [
    unit(Length, "m", 1.0, "ft", "meter|meters|metre|metres|เมตร|ม|متر|امتار"),
    unit(Length, "km", 1e3, "mi", "kilometer|kilometers|kilometre|kilometres|กิโลเมตร|กม|كيلومتر|كم"),
    unit(Length, "cm", 1e-2, "in", "centimeter|centimeters|centimetre|centimetres|เซนติเมตร|เซนต์|ซม|سنتيمتر|سم"),
    unit(Length, "mm", 1e-3, "in", "millimeter|millimeters|millimetre|millimetres|มิลลิเมตร|มม|مليمتر|مم"),
    unit(Length, "µm", 1e-6, "mm", "um|μm|micron|microns|micrometer|micrometers|ไมครอน|ميكرون"),
    unit(Length, "in", 0.0254, "cm", "inch|inches|\"|″|นิ้ว|بوصه|بوصات|انش"),
    unit(Length, "ft", FOOT, "m", "foot|feet|'|′|ฟุต|قدم|اقدام"),
    unit(Length, "yd", 0.9144, "m", "yard|yards|หลา|يارده"),
    unit(Length, "mi", MILE, "km", "mile|miles|ไมล์|ميل|اميال"),
    unit(Length, "nmi", 1852.0, "km", "nautical mile|nautical miles|ไมล์ทะเล|ميل بحري"),
    unit(Length, "วา", 2.0, "m", "wa"),
    unit(Length, "คืบ", 0.25, "cm", "khuep"),
    unit(Length, "ศอก", 0.5, "m", "sok"),
    unit(
        Area,
        "m²",
        1.0,
        "ft²",
        "m2|sqm|sq m|square meter|square meters|square metre|square metres|ตารางเมตร|ตรม|ตร.ม.|متر مربع|م2|م²",
    ),
    unit(
        Area,
        "km²",
        1e6,
        "mi²",
        "km2|sq km|square kilometer|square kilometers|square kilometre|square kilometres|ตารางกิโลเมตร|ตร.กม.|كيلومتر مربع|كم2",
    ),
    unit(Area, "cm²", 1e-4, "in²", "cm2|sq cm|square centimeter|square centimeters|ตารางเซนติเมตร|ตร.ซม."),
    unit(Area, "ft²", FOOT * FOOT, "m²", "ft2|sq ft|sqft|square foot|square feet|ตารางฟุต|قدم مربع"),
    unit(Area, "in²", 0.0254 * 0.0254, "cm²", "in2|sq in|square inch|square inches|ตารางนิ้ว"),
    unit(Area, "mi²", MILE * MILE, "km²", "mi2|sq mi|square mile|square miles|ตารางไมล์|ميل مربع"),
    unit(Area, "ha", 1e4, "ac", "hectare|hectares|เฮกตาร์|เฮกแตร์|هكتار"),
    unit(Area, "ac", 4_046.856_422_4, "ha", "acre|acres|เอเคอร์|فدان انجليزي"),
    unit(Area, "ไร่", 1600.0, "m²", "rai"),
    unit(Area, "งาน", 400.0, "m²", "ngan"),
    unit(Area, "ตร.ว.", 4.0, "m²", "ตารางวา|ตรว|square wa|sq wa"),
    unit(Volume, "L", 1.0, "gal", "l|liter|liters|litre|litres|ลิตร|لتر|لترات"),
    unit(Volume, "ml", 1e-3, "fl oz", "milliliter|milliliters|millilitre|millilitres|cc|มิลลิลิตร|มล|ซีซี|مليلتر|مل"),
    unit(Volume, "m³", 1e3, "ft³", "m3|cubic meter|cubic meters|cubic metre|cubic metres|ลูกบาศก์เมตร|ลบ.ม.|คิว|متر مكعب"),
    unit(Volume, "ft³", 28.316_846_592, "L", "ft3|cubic foot|cubic feet|ลูกบาศก์ฟุต|قدم مكعب"),
    unit(Volume, "gal", 3.785_411_784, "L", "gallon|gallons|แกลลอน|غالون|جالون"),
    unit(Volume, "qt", 0.946_352_946, "L", "quart|quarts"),
    unit(Volume, "pt", 0.473_176_473, "ml", "pint|pints|ไพน์"),
    unit(Volume, "cup", 0.236_588_236_5, "ml", "cups|ถ้วย|ถ้วยตวง|كوب|اكواب"),
    unit(Volume, "fl oz", 0.029_573_529_562_5, "ml", "floz|fluid ounce|fluid ounces"),
    unit(Volume, "tbsp", 0.014_786_764_781_25, "ml", "tablespoon|tablespoons|ช้อนโต๊ะ|ملعقه كبيره"),
    unit(Volume, "tsp", 0.004_928_921_593_75, "ml", "teaspoon|teaspoons|ช้อนชา|ملعقه صغيره"),
    unit(Mass, "kg", 1.0, "lb", "kilo|kilos|kilogram|kilograms|กิโลกรัม|กิโล|โล|กก|كيلوغرام|كيلوجرام|كيلو|كغ|كجم"),
    unit(Mass, "g", 1e-3, "oz", "gram|grams|กรัม|غرام|جرام|غ"),
    unit(Mass, "mg", 1e-6, "g", "milligram|milligrams|มิลลิกรัม|มก|مليغرام|ملغ"),
    unit(Mass, "t", 1e3, "lb", "ton|tons|tonne|tonnes|ตัน|طن|اطنان"),
    unit(Mass, "lb", POUND, "kg", "lbs|pound|pounds|ปอนด์|رطل|باوند"),
    unit(Mass, "oz", POUND / 16.0, "g", "ounce|ounces|ออนซ์|اونصه|اونصات"),
    unit(Mass, "st", POUND * 14.0, "kg", "stone|stones"),
    unit(Mass, "บาททอง", 0.015_244, "g", "บาททองคำ|ทอง|baht gold|gold baht"),
    unit(Mass, "ชั่ง", 1.2, "kg", "chang"),
    unit(Temperature, "K", 1.0, "°C", "kelvin|เคลวิน|كلفن"),
    Unit {
        more: 273.15, ..unit(Temperature, "°C", 1.0, "°F", "c|celsius|เซลเซียส|องศา|องศาเซลเซียส|مئويه|سيلسيوس")
    },
    Unit {
        more: 459.67 / 1.8,
        ..unit(Temperature, "°F", 1.0 / 1.8, "°C", "f|fahrenheit|ฟาเรนไฮต์|องศาฟาเรนไฮต์|فهرنهايت")
    },
    unit(Speed, "m/s", 1.0, "km/h", "mps|เมตรต่อวินาที|เมตร/วินาที|م/ث"),
    unit(Speed, "km/h", 1.0 / 3.6, "mph", "kmh|kph|กม./ชม.|กม/ชม|กิโลเมตรต่อชั่วโมง|كم/س"),
    unit(Speed, "mph", MILE / 3600.0, "km/h", "mi/h|miles per hour|ไมล์ต่อชั่วโมง"),
    unit(Speed, "kn", 1852.0 / 3600.0, "km/h", "knot|knots|kt|นอต|عقده"),
    unit(Time, "s", 1.0, "min", "sec|second|seconds|วินาที|วิ|ثانيه|ثواني"),
    unit(Time, "ms", 1e-3, "s", "millisecond|milliseconds|มิลลิวินาที|ملي ثانيه"),
    unit(Time, "min", 60.0, "h", "minute|minutes|นาที|دقيقه|دقائق"),
    unit(Time, "h", 3600.0, "min", "hr|hrs|hour|hours|ชั่วโมง|ชม|ساعه|ساعات"),
    unit(Time, "d", 86_400.0, "h", "day|days|วัน|يوم|ايام"),
    unit(Time, "wk", 604_800.0, "d", "week|weeks|สัปดาห์|อาทิตย์|اسبوع|اسابيع"),
    unit(Time, "yr", 31_557_600.0, "d", "year|years|ปี|سنه|سنوات"),
    unit(Data, "B", 1.0, "bit", "byte|bytes|ไบต์|بايت"),
    unit(Data, "bit", 0.125, "B", "bits|บิต|بت"),
    unit(Data, "kB", 1e3, "KiB", "KB|kilobyte|kilobytes|กิโลไบต์|كيلوبايت"),
    unit(Data, "MB", 1e6, "MiB", "megabyte|megabytes|เมกะไบต์|ميغابايت|ميجابايت"),
    unit(Data, "GB", 1e9, "GiB", "gigabyte|gigabytes|กิกะไบต์|غيغابايت|جيجابايت"),
    unit(Data, "TB", 1e12, "TiB", "terabyte|terabytes|เทระไบต์|تيرابايت"),
    unit(Data, "Mb", 125e3, "MB", "Mbit|megabit|megabits|เมกะบิต|ميغابت"),
    unit(Data, "Gb", 125e6, "MB", "Gbit|gigabit|gigabits|กิกะบิต|غيغابت"),
    unit(Data, "KiB", KIBI, "kB", "kibibyte|kibibytes"),
    unit(Data, "MiB", KIBI * KIBI, "MB", "mebibyte|mebibytes"),
    unit(Data, "GiB", KIBI * KIBI * KIBI, "GB", "gibibyte|gibibytes"),
    unit(Data, "TiB", KIBI * KIBI * KIBI * KIBI, "TB", "tebibyte|tebibytes"),
    unit(Energy, "kJ", 1.0, "kcal", "kilojoule|kilojoules|กิโลจูล|كيلوجول"),
    unit(Energy, "J", 1e-3, "kcal", "joule|joules|จูล|جول"),
    unit(Energy, "kcal", 4.184, "kJ", "cal|calorie|calories|kilocalorie|kilocalories|แคลอรี|แคล|กิโลแคลอรี|سعره|سعرات"),
    unit(Energy, "kWh", 3600.0, "kJ", "kilowatt hour|kilowatt hours|กิโลวัตต์ชั่วโมง|หน่วยไฟ"),
    unit(Power, "kW", 1.0, "hp", "kilowatt|kilowatts|กิโลวัตต์|كيلوواط"),
    unit(Power, "hp", 0.745_699_871_582_27, "kW", "horsepower|แรงม้า|حصان"),
    unit(Pressure, "bar", 1.0, "psi", "bars|บาร์|بار"),
    unit(Pressure, "psi", 0.068_947_572_931_683, "bar", "ปอนด์ต่อตารางนิ้ว"),
];

impl Unit {
    /// How many of the first unit of its kind it is.
    pub(crate) fn is(&self) -> f64 {
        self.is
    }
}

/// The unit that somebody has typed. `MB` and `Mb` are two, but `mb` is what most people mean by it.
pub(crate) fn called(name: &str) -> Option<&'static Unit> {
    let name = name.trim().trim_start_matches('°');
    let short = name.trim_end_matches('.');
    let own = |unit: &&Unit| unit.sign.trim_start_matches('°') == name;
    let written = |unit: &Unit, name: &str| unit.names.split('|').any(|known| known == name);
    let folded = fold(short);
    let same = |known: &str| fold(known.trim_start_matches('°').trim_end_matches('.')) == folded;
    let all = || ALL.iter().filter(|_| !folded.is_empty());
    let exact = all().find(own).or_else(|| all().find(|unit| written(unit, name)));
    exact.or_else(|| all().find(|unit| same(unit.sign) || unit.names.split('|').any(same)))
}

/// Nothing for two units that have nothing to do with each other.
pub(crate) fn change(number: f64, from: &Unit, to: &Unit) -> Option<f64> {
    if from.kind != to.kind {
        return None;
    }
    let first = number * from.is + from.more;
    // Colder than cold there is nothing.
    if from.kind == Kind::Temperature && first < -1e-9 {
        return None;
    }
    Some((first - to.more) / to.is).filter(|number| number.is_finite())
}

#[cfg(test)]
mod tests {
    use super::{ALL, called, change};

    #[test]
    fn every_unit_is_found_by_its_sign_and_its_names_and_has_another() {
        for unit in &ALL {
            assert_eq!(called(unit.sign).map(|it| it.sign), Some(unit.sign));
            for name in unit.names.split('|') {
                assert_eq!(called(name).map(|it| it.sign), Some(unit.sign), "{name}");
            }
            let other = called(unit.other).expect(unit.other);
            assert_eq!((other.sign, other.kind), (unit.other, unit.kind));
            let there = change(3.0, unit, other).and_then(|number| change(number, other, unit)).unwrap();
            assert!((there - 3.0).abs() < 1e-9, "{}", unit.sign);
        }
    }

    #[test]
    fn large_letters_count_only_where_they_tell_something() {
        let sign = |name| called(name).map(|unit| unit.sign);
        assert_eq!((sign("MB"), sign("Mb"), sign("mb")), (Some("MB"), Some("Mb"), Some("MB")));
        assert_eq!((sign("KM"), sign("Kg"), sign("กม."), sign("°c")), (Some("km"), Some("kg"), Some("km"), Some("°C")));
        for wrong in ["", " ", "°", ".", "parsec", "k m", "🙂"] {
            assert_eq!(sign(wrong), None, "{wrong}");
        }
    }
}
