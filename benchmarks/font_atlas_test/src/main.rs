use egui::{FontDefinitions, FontData, FontFamily, epaint::text::Fonts, FontId};
use std::time::Instant;

fn get_process_memory() -> (f64, f64) {
    let smaps = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
    let mut rss = 0.0;
    let mut pss = 0.0;
    for line in smaps.lines() {
        if line.starts_with("Rss:") {
            if let Some(val) = line.split_whitespace().nth(1) {
                rss = val.parse::<f64>().unwrap_or(0.0) / 1024.0;
            }
        }
        if line.starts_with("Pss:") {
            if let Some(val) = line.split_whitespace().nth(1) {
                pss = val.parse::<f64>().unwrap_or(0.0) / 1024.0;
            }
        }
    }
    (rss, pss)
}

fn main() {
    let (rss0, pss0) = get_process_memory();
    println!("=== 1. Clean Process Baseline ===");
    println!("RSS: {:.2} MB, PSS: {:.2} MB", rss0, pss0);

    // Read the NotoSansCJK font file
    let font_path = "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc";
    let font_bytes = match std::fs::read(font_path) {
        Ok(b) => {
            println!("Loaded font file: {} ({:.2} MB)", font_path, b.len() as f64 / (1024.0 * 1024.0));
            b
        }
        Err(e) => {
            println!("Failed to read font {}: {}", font_path, e);
            return;
        }
    };

    let (rss_font_loaded, _) = get_process_memory();
    println!("=== 2. Memory After Reading Font Bytes into RAM ===");
    println!("RSS: {:.2} MB (Delta: +{:.2} MB)", rss_font_loaded, rss_font_loaded - rss0);

    let mut font_defs = FontDefinitions::default();
    font_defs.font_data.insert(
        "noto_cjk".to_owned(),
        FontData::from_owned(font_bytes),
    );
    font_defs
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .push("noto_cjk".to_owned());

    let (rss_defs, _) = get_process_memory();
    println!("=== 3. Memory After Adding to FontDefinitions ===");
    println!("RSS: {:.2} MB (Delta: +{:.2} MB)", rss_defs, rss_defs - rss0);

    let fonts = Fonts::new(
        1.0, // pixels_per_point
        2048, // max_texture_side
        font_defs,
    );

    let (rss_fonts_init, _) = get_process_memory();
    let atlas = fonts.texture_atlas();
    let [w0, h0] = atlas.lock().size();
    println!("=== 4. Memory After Fonts::new Initialized ===");
    println!("RSS: {:.2} MB (Delta: +{:.2} MB)", rss_fonts_init, rss_fonts_init - rss0);
    println!("Initial Atlas Size: {} x {} ({} KB)", w0, h0, (w0 * h0) / 1024);

    let font_id = FontId::proportional(14.0);

    // Render 1,000 unique CJK characters (simulate browsing Japanese / Chinese tracks)
    println!("\n--- 5. Rendering 1,000 Unique CJK Glyphs ---");
    let cjk_sample = "天地玄黄宇宙洪荒日月盈昃辰宿列张寒来暑往秋收冬藏闰余成岁律吕调阳云腾致雨露结为霜金生丽水玉出昆冈剑号巨阙珠称夜光果珍李柰菜重芥姜海咸河淡鳞潜羽翔龙师火帝鸟官人皇始制文字乃服衣裳推位让国有虞陶唐吊民伐罪周发殷汤坐朝问道垂拱平章爱育黎首臣伏戎羌遐迩一体率宾归王鸣凤在竹白驹食场化被草木赖及万方盖此身发四大五常恭惟鞠养岂敢毁伤女慕贞洁男效才良知过必改得能莫忘罔谈彼短靡恃己长信使可覆器欲难量墨悲丝染诗赞羔羊景行维贤克念作圣德建名立形端表正空谷传声虚堂习听祸因恶积福缘善庆尺璧非宝寸阴是竞资父事师曰严与敬孝当竭力忠则尽命临深履薄夙兴温凊似兰斯馨如松之盛川流不息渊澄取映容止若思言辞安定笃初诚美慎终宜令荣业所基籍甚无竟学优登仕摄职从政存以甘棠去而益咏乐殊贵贱礼别尊卑上和下睦夫唱妇随";
    let t0 = Instant::now();
    let chars: Vec<char> = cjk_sample.chars().collect();
    for chunk in chars.chunks(10) {
        let s: String = chunk.iter().collect();
        let title = format!("Track - {}", s);
        let _galley = fonts.layout_no_wrap(title, font_id.clone(), egui::Color32::WHITE);
    }
    let dur = t0.elapsed();
    let [w1, h1] = atlas.lock().size();
    let (rss_cjk, _) = get_process_memory();
    println!("Rendered in: {:?}", dur);
    println!("New Atlas Size: {} x {} ({} KB)", w1, h1, (w1 * h1) / 1024);
    println!("RSS After 1,000 CJK Glyphs: {:.2} MB (Delta: +{:.2} MB)", rss_cjk, rss_cjk - rss0);

    // Render 3,000 more Japanese / Chinese track titles
    println!("\n--- 6. Rendering 3,000 Unique Japanese / Anime / J-Pop Track Titles ---");
    let jpop_samples = [
        "RADWIMPS - 前前前世 (movie ver.) - 君の名は。",
        "米津玄師 - Lemon - アンナチュラル 主題歌",
        "宇多田ヒカル - One Last Kiss - シン・エヴァンゲリオン劇場版",
        "ヨルシカ - ただ君に晴れ - 負け犬にアンコールはいらない",
        "ずっと真夜中でいいのに。 - 秒針を噛む - 正しい偽りからの起床",
        "Eve - 廻廻奇譚 - 呪術廻戦 OP",
        "LiSA - 紅蓮華 - 鬼滅の刃 オープニングテーマ",
        "YOASOBI - 夜に駆ける - THE BOOK",
        "King Gnu - 白日 - 日本テレビ系土曜ドラマ",
        "Ado - うっせぇわ - 狂言",
    ];
    let t1 = Instant::now();
    for i in 0..3000 {
        let s = jpop_samples[i % jpop_samples.len()];
        let title = format!("[#{:04}] {}", i, s);
        let _galley = fonts.layout_no_wrap(title, font_id.clone(), egui::Color32::WHITE);
    }
    let dur1 = t1.elapsed();
    let [w2, h2] = atlas.lock().size();
    let (rss_final, pss_final) = get_process_memory();
    println!("Rendered 3,000 tracks in: {:?}", dur1);
    println!("Final Atlas Size: {} x {} ({} KB = {:.2} MB raw texture)", w2, h2, (w2 * h2) / 1024, (w2 * h2) as f64 / (1024.0 * 1024.0));
    println!("=== Final Total Process Memory ===");
    println!("RSS: {:.2} MB, PSS: {:.2} MB (Total Net Expansion: +{:.2} MB)", rss_final, pss_final, rss_final - rss0);
}
