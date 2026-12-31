//! The small pictures that are typed into texts.

use plumora_look::words::Words;
use plumora_search::{Field, Query};

use super::view::{Row, Sign};

/// Each with its name in English, Thai and Arabic, and after that what else people look for.
const ALL: [(&str, [&str; 3], &str); 194] = [
    ("😀", ["Happy", "ดีใจ", "سعيد"], "smile grin ยิ้ม ابتسامة"),
    ("😄", ["Laughing eyes", "ยิ้มตาหยี", "عيون ضاحكة"], "smile happy ยิ้ม ابتسامة"),
    ("😁", ["Big smile", "ยิ้มกว้าง", "ابتسامة عريضة"], "grin teeth ยิงฟัน"),
    ("😆", ["Laughing", "หัวเราะ", "ضحك"], "haha lol ฮ่า"),
    ("😂", ["Tears of joy", "หัวเราะจนน้ำตาไหล", "دموع الفرح"], "lol haha laugh cry ขำ ฮา ضحك"),
    ("🤣", ["Rolling on the floor", "ขำกลิ้ง", "يتدحرج ضحكًا"], "rofl lol laugh หัวเราะ ضحك"),
    ("🙂", ["Slight smile", "ยิ้มนิดๆ", "ابتسامة خفيفة"], "ok fine โอเค"),
    ("😊", ["Blushing", "ยิ้มเขิน", "خجل"], "smile shy warm เขิน ابتسامة"),
    ("😇", ["Angel", "เทวดา", "ملاك"], "halo good innocent นางฟ้า"),
    ("🥰", ["In love", "หลงรัก", "مغرم"], "hearts smile love รัก حب"),
    ("😍", ["Heart eyes", "ตาเป็นหัวใจ", "عيون القلوب"], "love wow รัก ชอบ حب"),
    ("😘", ["Kiss", "ส่งจูบ", "قبلة"], "love จุ๊บ حب"),
    ("😋", ["Tasty", "อร่อย", "لذيذ"], "yum food tongue หิว طعام"),
    ("😜", ["Winking tongue", "แลบลิ้นขยิบตา", "لسان وغمزة"], "joke silly ล้อเล่น"),
    ("😎", ["Cool", "เท่", "رائع"], "sunglasses แว่นดำ نظارة"),
    ("🤩", ["Star eyes", "ตาเป็นดาว", "عيون النجوم"], "wow excited ตื่นเต้น"),
    ("🥳", ["Party", "ฉลอง", "احتفال"], "birthday วันเกิด ปาร์ตี้ عيد"),
    ("😉", ["Wink", "ขยิบตา", "غمزة"], "joke ล้อเล่น"),
    ("🤗", ["Hug", "กอด", "عناق"], "thanks อ้อมกอด"),
    ("🤔", ["Thinking", "คิด", "تفكير"], "hmm question สงสัย"),
    ("🤫", ["Quiet", "เงียบ", "هدوء"], "secret shush ความลับ سر"),
    ("🤐", ["Zipped mouth", "รูดซิปปาก", "فم مغلق"], "secret quiet เงียบ سر"),
    ("😐", ["Neutral", "เฉยๆ", "محايد"], "meh"),
    ("😑", ["No words", "พูดไม่ออก", "بلا كلام"], "meh เซ็ง"),
    ("🙄", ["Rolling eyes", "กลอกตา", "يقلب عينيه"], "bored เบื่อ"),
    ("😏", ["Smirk", "ยิ้มมุมปาก", "ابتسامة ماكرة"], "sly เจ้าเล่ห์"),
    ("😬", ["Awkward", "กระอักกระอ่วน", "محرج"], "grimace teeth"),
    ("😴", ["Asleep", "หลับ", "نائم"], "sleep tired zzz นอน ง่วง نوم"),
    ("🥱", ["Yawn", "หาว", "تثاؤب"], "tired bored ง่วง เบื่อ"),
    ("😌", ["Relieved", "โล่งใจ", "مرتاح"], "calm สบายใจ"),
    ("😔", ["Thoughtful", "ซึม", "حزين متأمل"], "sad เศร้า حزن"),
    ("😢", ["Crying", "ร้องไห้", "بكاء"], "sad tear เศร้า น้ำตา حزن"),
    ("😭", ["Sobbing", "ร้องไห้โฮ", "بكاء شديد"], "sad cry เศร้า حزن"),
    ("🥺", ["Please", "อ้อนวอน", "رجاء"], "beg puppy eyes ขอร้อง"),
    ("😤", ["Huffing", "ฮึดฮัด", "نفخ"], "angry proud โมโห"),
    ("😠", ["Angry", "โกรธ", "غاضب"], "mad โมโห"),
    ("😡", ["Furious", "โกรธจัด", "غاضب جدًا"], "mad angry red โมโห"),
    ("🤬", ["Swearing", "สบถ", "شتم"], "angry mad ด่า โกรธ"),
    ("😱", ["Screaming", "กรีดร้อง", "صراخ"], "scared fear shock ตกใจ กลัว خوف"),
    ("😨", ["Afraid", "กลัว", "خائف"], "fear scared ตกใจ خوف"),
    ("😳", ["Flushed", "หน้าแดง", "محمر الوجه"], "shy embarrassed อาย เขิน"),
    ("🤯", ["Mind blown", "สมองระเบิด", "مذهول"], "wow shock อึ้ง"),
    ("😮", ["Surprised", "ประหลาดใจ", "متفاجئ"], "wow oh ว้าว"),
    ("😅", ["Sweating smile", "ยิ้มเหงื่อตก", "ابتسامة مع عرق"], "phew nervous แห้ง"),
    ("😷", ["Mask", "ใส่หน้ากาก", "كمامة"], "ill sick ป่วย مرض"),
    ("🤒", ["Fever", "มีไข้", "حمى"], "ill sick ป่วย مرض"),
    ("🤢", ["Nausea", "คลื่นไส้", "غثيان"], "ill sick ป่วย อ้วก"),
    ("🥵", ["Hot", "ร้อน", "حر"], "sweat heat เหงื่อ"),
    ("🥶", ["Cold", "หนาว", "برد"], "freezing ice"),
    ("😵", ["Dizzy", "มึน", "دوار"], "confused งง"),
    ("🤓", ["Nerd", "เด็กเรียน", "مجتهد"], "glasses smart แว่น"),
    ("😈", ["Devil", "ปีศาจ", "شيطان"], "evil horns"),
    ("👻", ["Ghost", "ผี", "شبح"], "halloween boo ฮาโลวีน"),
    ("💀", ["Skull", "หัวกะโหลก", "جمجمة"], "dead ตาย"),
    ("👽", ["Alien", "มนุษย์ต่างดาว", "كائن فضائي"], "space ufo เอเลี่ยน"),
    ("🤖", ["Robot", "หุ่นยนต์", "روبوت"], "bot ai"),
    ("💩", ["Poo", "อึ", "براز"], "shit ขี้"),
    ("🤷", ["Shrug", "ยักไหล่", "لا أدري"], "dunno ไม่รู้"),
    ("🤦", ["Facepalm", "กุมขมับ", "يد على الوجه"], "oh no เซ็ง"),
    ("🙋", ["Raised hand", "ยกมือถาม", "رفع اليد"], "question me ถาม"),
    ("🙇", ["Bowing", "โค้งคำนับ", "انحناء"], "sorry thanks ขอโทษ"),
    ("👍", ["Thumbs up", "ยกนิ้วให้", "إبهام لأعلى"], "good yes ok like ดี เยี่ยม ใช่ نعم"),
    ("👎", ["Thumbs down", "คว่ำนิ้ว", "إبهام لأسفل"], "bad no ไม่ดี لا"),
    ("👌", ["OK", "โอเค", "موافق"], "good perfect ดี"),
    ("👏", ["Clapping", "ปรบมือ", "تصفيق"], "bravo well done เก่ง"),
    ("🙌", ["Hooray", "ชูมือดีใจ", "مرحى"], "celebrate hands เย้"),
    ("🙏", ["Thank you", "ขอบคุณ", "شكرًا"], "please pray ไหว้ ขอ صلاة"),
    ("🤝", ["Handshake", "จับมือ", "مصافحة"], "deal agree ตกลง اتفاق"),
    ("👋", ["Waving", "โบกมือ", "تلويح"], "hello bye hi สวัสดี บาย مرحبا"),
    ("💪", ["Strong", "แข็งแรง", "قوي"], "muscle สู้ กล้าม"),
    ("✌️", ["Victory", "สู้ตาย", "نصر"], "peace two สองนิ้ว"),
    ("🤞", ["Fingers crossed", "ขอให้โชคดี", "حظ سعيد"], "luck hope โชค"),
    ("🤟", ["Love you", "ไอเลิฟยู", "أحبك"], "hand rock รัก حب"),
    ("👉", ["Pointing right", "ชี้ขวา", "يشير لليمين"], "hand that"),
    ("👈", ["Pointing left", "ชี้ซ้าย", "يشير لليسار"], "hand this"),
    ("👆", ["Pointing up", "ชี้ขึ้น", "يشير لأعلى"], "hand above"),
    ("👇", ["Pointing down", "ชี้ลง", "يشير لأسفل"], "hand below"),
    ("✍️", ["Writing", "เขียน", "كتابة"], "sign pen เซ็น"),
    ("👀", ["Eyes", "ตามอง", "عيون"], "look see ดู"),
    ("🧠", ["Brain", "สมอง", "دماغ"], "smart think คิด"),
    ("❤️", ["Red heart", "หัวใจแดง", "قلب أحمر"], "love รัก حب"),
    ("🧡", ["Orange heart", "หัวใจส้ม", "قلب برتقالي"], "love รัก حب"),
    ("💛", ["Yellow heart", "หัวใจเหลือง", "قلب أصفر"], "love รัก حب"),
    ("💚", ["Green heart", "หัวใจเขียว", "قلب أخضر"], "love รัก حب"),
    ("💙", ["Blue heart", "หัวใจน้ำเงิน", "قلب أزرق"], "love รัก حب"),
    ("💜", ["Purple heart", "หัวใจม่วง", "قلب بنفسجي"], "love รัก حب"),
    ("🖤", ["Black heart", "หัวใจดำ", "قلب أسود"], "love รัก حب"),
    ("💔", ["Broken heart", "อกหัก", "قلب مكسور"], "sad love เศร้า"),
    ("💕", ["Two hearts", "หัวใจสองดวง", "قلبان"], "love รัก حب"),
    ("🔥", ["Fire", "ไฟ", "نار"], "hot great ร้อน สุดยอด"),
    ("✨", ["Sparkles", "ประกาย", "بريق"], "new shiny magic ใหม่ جديد"),
    ("⭐", ["Star", "ดาว", "نجمة"], "favorite โปรด"),
    ("💯", ["Hundred points", "ร้อยคะแนน", "مئة نقطة"], "100 perfect เต็ม"),
    ("💥", ["Bang", "ระเบิด", "انفجار"], "boom ตูม"),
    ("💤", ["Zzz", "คร่อกฟี้", "نوم"], "sleep นอน"),
    ("💬", ["Speech bubble", "คำพูด", "كلام"], "chat talk แชต คุย"),
    ("🎉", ["Celebration", "ยินดีด้วย", "تهانينا"], "party congratulations ฉลอง احتفال"),
    ("🎂", ["Birthday cake", "เค้กวันเกิด", "كعكة عيد ميلاد"], "party วันเกิด"),
    ("🎁", ["Present", "ของขวัญ", "هدية"], "gift"),
    ("🎈", ["Balloon", "ลูกโป่ง", "بالون"], "party ปาร์ตี้"),
    ("🎄", ["Christmas tree", "ต้นคริสต์มาส", "شجرة عيد الميلاد"], "xmas"),
    ("🏆", ["Trophy", "ถ้วยรางวัล", "كأس"], "win prize ชนะ فوز"),
    ("🥇", ["Gold medal", "เหรียญทอง", "ميدالية ذهبية"], "first win ที่หนึ่ง فوز"),
    ("🎵", ["Music", "เพลง", "موسيقى"], "note song โน้ต أغنية"),
    ("🎮", ["Game", "เกม", "لعبة"], "play controller"),
    ("🎬", ["Film", "ภาพยนตร์", "فيلم"], "movie หนัง"),
    ("📷", ["Camera", "กล้อง", "كاميرا"], "photo picture ถ่ายรูป صورة"),
    ("🎨", ["Painting", "วาดรูป", "رسم"], "art color ศิลปะ فن"),
    ("⚽", ["Football", "ฟุตบอล", "كرة القدم"], "soccer sport ball บอล رياضة"),
    ("🏀", ["Basketball", "บาสเกตบอล", "كرة السلة"], "sport ball رياضة"),
    ("🏃", ["Running", "วิ่ง", "ركض"], "sport fast กีฬา رياضة"),
    ("🚴", ["Cycling", "ปั่นจักรยาน", "ركوب الدراجة"], "bike sport กีฬา"),
    ("🏊", ["Swimming", "ว่ายน้ำ", "سباحة"], "sport pool กีฬา"),
    ("🐶", ["Dog", "หมา", "كلب"], "pet animal สุนัข حيوان"),
    ("🐱", ["Cat", "แมว", "قطة"], "pet animal حيوان"),
    ("🐭", ["Mouse", "หนู", "فأر"], "animal حيوان"),
    ("🐰", ["Rabbit", "กระต่าย", "أرنب"], "animal bunny حيوان"),
    ("🐻", ["Bear", "หมี", "دب"], "animal حيوان"),
    ("🐼", ["Panda", "แพนด้า", "باندا"], "animal bear หมี حيوان"),
    ("🐯", ["Tiger", "เสือ", "نمر"], "animal حيوان"),
    ("🐮", ["Cow", "วัว", "بقرة"], "animal حيوان"),
    ("🐷", ["Pig", "หมู", "خنزير"], "animal حيوان"),
    ("🐘", ["Elephant", "ช้าง", "فيل"], "animal thailand ไทย حيوان"),
    ("🐵", ["Monkey", "ลิง", "قرد"], "animal حيوان"),
    ("🐔", ["Chicken", "ไก่", "دجاجة"], "animal bird طائر"),
    ("🐦", ["Bird", "นก", "طائر"], "animal حيوان"),
    ("🐧", ["Penguin", "เพนกวิน", "بطريق"], "linux tux bird"),
    ("🐟", ["Fish", "ปลา", "سمكة"], "animal sea ทะเล"),
    ("🐢", ["Turtle", "เต่า", "سلحفاة"], "slow ช้า"),
    ("🐍", ["Snake", "งู", "ثعبان"], "python"),
    ("🦀", ["Crab", "ปู", "سلطعون"], "rust sea ทะเล"),
    ("🐞", ["Ladybird", "เต่าทอง", "دعسوقة"], "bug beetle บั๊ก"),
    ("🐛", ["Caterpillar", "หนอน", "يرقة"], "bug insect บั๊ก"),
    ("🦋", ["Butterfly", "ผีเสื้อ", "فراشة"], "insect แมลง"),
    ("🌸", ["Blossom", "ดอกซากุระ", "زهرة الكرز"], "flower ดอกไม้ زهرة"),
    ("🌹", ["Rose", "กุหลาบ", "وردة"], "flower love ดอกไม้ زهرة"),
    ("🌻", ["Sunflower", "ทานตะวัน", "عباد الشمس"], "flower ดอกไม้ زهرة"),
    ("🌳", ["Tree", "ต้นไม้", "شجرة"], "nature forest ป่า"),
    ("🌵", ["Cactus", "กระบองเพชร", "صبار"], "plant desert"),
    ("🍀", ["Clover", "ใบโคลเวอร์", "برسيم"], "luck โชค حظ"),
    ("☀️", ["Sun", "พระอาทิตย์", "شمس"], "weather sunny แดด อากาศ طقس"),
    ("🌙", ["Moon", "พระจันทร์", "قمر"], "night กลางคืน ليل"),
    ("☁️", ["Cloud", "เมฆ", "سحابة"], "weather อากาศ طقس"),
    ("🌧️", ["Rain", "ฝนตก", "مطر"], "weather อากาศ طقس"),
    ("⚡", ["Lightning", "สายฟ้า", "برق"], "fast power ไฟฟ้า เร็ว كهرباء"),
    ("❄️", ["Snowflake", "หิมะ", "ثلج"], "cold winter หนาว شتاء"),
    ("🌈", ["Rainbow", "รุ้ง", "قوس قزح"], "color สี"),
    ("🌊", ["Wave", "คลื่น", "موجة"], "sea water ทะเล بحر"),
    ("🌍", ["Earth", "โลก", "الأرض"], "world globe عالم"),
    ("🍎", ["Apple", "แอปเปิล", "تفاحة"], "fruit ผลไม้ فاكهة"),
    ("🍌", ["Banana", "กล้วย", "موزة"], "fruit ผลไม้ فاكهة"),
    ("🍓", ["Strawberry", "สตรอว์เบอร์รี", "فراولة"], "fruit ผลไม้ فاكهة"),
    ("🍉", ["Watermelon", "แตงโม", "بطيخ"], "fruit ผลไม้ فاكهة"),
    ("🥭", ["Mango", "มะม่วง", "مانجو"], "fruit ผลไม้ فاكهة"),
    ("🍚", ["Rice", "ข้าว", "أرز"], "food อาหาร طعام"),
    ("🍜", ["Noodles", "ก๋วยเตี๋ยว", "نودلز"], "soup ramen food อาหาร طعام"),
    ("🍕", ["Pizza", "พิซซ่า", "بيتزا"], "food อาหาร طعام"),
    ("🍔", ["Burger", "เบอร์เกอร์", "برغر"], "food อาหาร طعام"),
    ("🍟", ["Chips", "เฟรนช์ฟรายส์", "بطاطس مقلية"], "fries food มันฝรั่ง طعام"),
    ("🍣", ["Sushi", "ซูชิ", "سوشي"], "food fish อาหาร طعام"),
    ("🍰", ["Cake", "เค้ก", "كعكة"], "sweet dessert ของหวาน"),
    ("🍦", ["Ice cream", "ไอศกรีม", "مثلجات"], "sweet dessert ของหวาน ไอติม"),
    ("🍫", ["Chocolate", "ช็อกโกแลต", "شوكولاتة"], "sweet ขนม"),
    ("🌶️", ["Chili", "พริก", "فلفل حار"], "hot spicy เผ็ด"),
    ("☕", ["Coffee", "กาแฟ", "قهوة"], "drink tea break เครื่องดื่ม"),
    ("🍵", ["Tea", "ชา", "شاي"], "drink green เครื่องดื่ม"),
    ("🧋", ["Bubble tea", "ชานมไข่มุก", "شاي الفقاعات"], "drink milk เครื่องดื่ม"),
    ("🍺", ["Beer", "เบียร์", "جعة"], "drink cheers เครื่องดื่ม"),
    ("🚗", ["Car", "รถยนต์", "سيارة"], "drive travel เดินทาง"),
    ("🚌", ["Bus", "รถเมล์", "حافلة"], "travel เดินทาง รถบัส"),
    ("🚆", ["Train", "รถไฟ", "قطار"], "travel เดินทาง سفر"),
    ("✈️", ["Plane", "เครื่องบิน", "طائرة"], "travel fly เดินทาง سفر"),
    ("🚀", ["Rocket", "จรวด", "صاروخ"], "launch fast space เร็ว"),
    ("🏠", ["House", "บ้าน", "منزل"], "home"),
    ("🏖️", ["Beach", "ชายหาด", "شاطئ"], "holiday sea ทะเล เที่ยว"),
    ("💻", ["Laptop", "แล็ปท็อป", "حاسوب محمول"], "computer work คอมพิวเตอร์ งาน"),
    ("📱", ["Phone", "โทรศัพท์", "هاتف"], "mobile มือถือ"),
    ("📧", ["Email", "อีเมล", "بريد إلكتروني"], "mail letter จดหมาย"),
    ("📅", ["Calendar", "ปฏิทิน", "تقويم"], "date day วันที่"),
    ("📌", ["Pin", "ปักหมุด", "دبوس"], "important here สำคัญ"),
    ("📎", ["Paperclip", "คลิปหนีบกระดาษ", "مشبك ورق"], "attach file แนบ"),
    ("📝", ["Note", "จดโน้ต", "ملاحظة"], "write memo เขียน"),
    ("📚", ["Books", "หนังสือ", "كتب"], "read study อ่าน เรียน"),
    ("💡", ["Idea", "ไอเดีย", "فكرة"], "light bulb หลอดไฟ"),
    ("🔒", ["Locked", "ล็อก", "مقفل"], "secret safe ปลอดภัย"),
    ("🔑", ["Key", "กุญแจ", "مفتاح"], "password รหัสผ่าน"),
    ("⏰", ["Alarm clock", "นาฬิกาปลุก", "منبه"], "time เวลา وقت"),
    ("💰", ["Money", "เงิน", "مال"], "cash rich รวย"),
    ("✅", ["Done", "เสร็จแล้ว", "تم"], "check yes ok ถูก ใช่ نعم"),
    ("❌", ["Wrong", "ผิด", "خطأ"], "no cross ไม่ لا"),
    ("❓", ["Question", "คำถาม", "سؤال"], "what ถาม"),
    ("❗", ["Exclamation", "สำคัญ", "مهم"], "important attention"),
    ("⚠️", ["Warning", "คำเตือน", "تحذير"], "attention ระวัง"),
    ("🇹🇭", ["Thailand", "ประเทศไทย", "تايلاند"], "flag thai ธงชาติ علم"),
];

/// By the text that was typed. Nothing typed shows them all.
pub fn rows(text: &str, words: &Words) -> Vec<Row> {
    let query = Query::new(text);
    let own = match words.language().code() {
        "th" => 1,
        "ar" => 2,
        _ => 0,
    };
    let rank = |names: &[&str; 3], others: &str| {
        let names = names.iter().map(|name| Field::new(name, 80));
        query.rank(&names.chain([Field::new(others, 40)]).collect::<Vec<_>>())
    };
    let ranked = ALL.iter().enumerate().filter_map(|(number, (sign, names, others))| {
        let rank = if query.is_empty() { 0 } else { rank(names, others)? };
        let (title, about) = (names[own].to_string(), sign.to_string());
        Some((rank, Row { number: number as u32, title, about, sign: Sign::Text, can: true }))
    });
    let mut ranked: Vec<_> = ranked.collect();
    ranked.sort_by_key(|(rank, _)| u32::MAX - rank);
    ranked.into_iter().map(|(_, row)| row).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use plumora_look::words::{Language, Words};

    use super::{ALL, rows};

    #[test]
    fn they_are_found_in_all_languages() {
        let words = Words::of(Language::from_locale("th_TH.UTF-8"));
        let first = |text: &str| rows(text, &words).into_iter().next().map(|row| (row.about, row.title));
        for (text, sign, name) in [("coffee", "☕", "กาแฟ"), ("กาแฟ", "☕", "กาแฟ"), ("قهوة", "☕", "กาแฟ")]
        {
            assert_eq!(first(text), Some((sign.into(), name.into())), "{text}");
        }
        assert_eq!(rows("", &words).len(), ALL.len());
        assert!(rows("no such thing at all", &words).is_empty());
    }

    #[test]
    fn each_is_there_once() {
        let signs: BTreeSet<&str> = ALL.iter().map(|(sign, ..)| *sign).collect();
        assert_eq!(signs.len(), ALL.len());
    }
}
