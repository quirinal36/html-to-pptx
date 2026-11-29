use crate::{
    ExportReport,
    browser::{Cover, Layer, Rect, WebFont},
    motion::{self, Clip, Recording},
    project::Project,
};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, prelude::BASE64_STANDARD};
use rpptx::{
    AutofitMode, CT_TextCharacterProperties, ColorChoice, EmbeddedFont, EmbeddedFontKind,
    EmbeddedMediaInput, Emu, Fill, FontEmbeddingLicense, MediaKind, MediaPlaybackSettings,
    MediaPlaybackTrigger, MediaPoster, MediaSourceInput, Percent1000, Presentation, RgbColor,
    SolidFill, TextAnchor, TextFont, TextPointValue,
};
use serde::Deserialize;
use std::{fs, path::Path};

fn emu(px: f64) -> Emu {
    Emu((px * 9_525.0).round() as i64)
}

impl Rect {
    fn coords(&self) -> [Emu; 4] {
        [self.x, self.y, self.w, self.h].map(emu)
    }
}

fn picture(project: &Project, src: &str) -> Result<(Vec<u8>, String)> {
    if src.starts_with("data:") {
        let (mime, encoded) = src.split_once(',').context("잘못된 이미지 데이터입니다.")?;
        let name = match mime {
            "data:image/png;base64" => "image.png",
            "data:image/jpeg;base64" => "image.jpg",
            _ => bail!("지원하지 않는 이미지 데이터 형식입니다. {mime}"),
        };
        return Ok((BASE64_STANDARD.decode(encoded)?, name.into()));
    }
    let file = project.file(src)?;
    Ok((
        fs::read(&file)?,
        file.file_name().unwrap().to_string_lossy().into_owned(),
    ))
}

// The first release automatically embeds project fonts with an accompanying SIL OFL notice.
// Other families remain editable by name and are reported to the presenter.
fn embed_font(project: &Project, deck: &mut Presentation, font: &WebFont) -> Result<()> {
    let address = url::Url::parse(&font.src)?;
    let notice = address.join("OFL.txt")?;
    let licensed = project
        .file(notice.as_str())
        .ok()
        .and_then(|p| fs::read_to_string(p).ok())
        .is_some_and(|s| {
            s.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_ascii_lowercase()
                .contains("licensed under the sil open font license, version 1.1")
        });
    ensure!(
        licensed,
        "이 버전은 같은 폴더의 OFL.txt로 내장 조건을 확인합니다."
    );
    let raw = fs::read(project.file(&font.src)?)?;
    let bytes = if raw.starts_with(b"wOF2") {
        wuff::decompress_woff2(&raw).map_err(|e| anyhow::anyhow!("WOFF2 디코딩 실패. {e:?}"))?
    } else {
        raw
    };
    let face = ttf_parser::Face::parse(&bytes, 0).context("OpenType 글꼴을 읽을 수 없습니다.")?;
    ensure!(
        matches!(
            face.permissions(),
            Some(ttf_parser::Permissions::Editable | ttf_parser::Permissions::Installable)
        ) && face.is_outline_embedding_allowed(),
        "글꼴의 편집용 내장이 허용되지 않습니다."
    );
    let kind = match (font.bold, font.italic) {
        (false, false) => EmbeddedFontKind::Regular,
        (true, false) => EmbeddedFontKind::Bold,
        (false, true) => EmbeddedFontKind::Italic,
        (true, true) => EmbeddedFontKind::BoldItalic,
    };
    deck.embed_font(
        &font.family,
        EmbeddedFont::new(
            kind,
            bytes,
            FontEmbeddingLicense::new(true, "SIL Open Font License 1.1"),
        ),
    )?;
    Ok(())
}

fn set_crop(deck: &mut Presentation, index: usize, crop: [f64; 4]) -> Result<()> {
    let [left, top, right, bottom] = crop.map(|v| Percent1000((v * 100_000.0).round() as i32));
    deck.slide_mut(0)
        .unwrap()
        .shape_mut(index)
        .unwrap()
        .set_crop(left, top, right, bottom)?;
    Ok(())
}

#[derive(Deserialize)]
struct Stream {
    codec_type: String,
    codec_name: String,
}

fn check_mp4(path: &Path) -> Result<()> {
    #[derive(Deserialize)]
    struct Probe {
        streams: Vec<Stream>,
    }
    ensure!(
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4")),
        "동영상을 H.264 MP4로 저장해 다시 연결하세요. {}",
        path.display()
    );
    let output = motion::media_command("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_type,codec_name",
            "-of",
            "json",
        ])
        .arg(path)
        .output()
        .context(
            "동영상을 검사하려면 FFmpeg의 ffprobe를 설치하거나 FFPROBE에 실행 경로를 지정하세요.",
        )?;
    ensure!(
        output.status.success(),
        "동영상을 열 수 없습니다. {}",
        path.display()
    );
    let probe: Probe = serde_json::from_slice(&output.stdout)?;
    ensure!(
        probe
            .streams
            .iter()
            .any(|s| s.codec_type == "video" && s.codec_name == "h264")
            && probe.streams.iter().all(|s| match s.codec_type.as_str() {
                "audio" => s.codec_name == "aac",
                "video" => s.codec_name == "h264",
                _ => true,
            }),
        "PowerPoint에서 재생하도록 H.264 영상과 AAC 오디오(또는 무음)로 변환하세요. {}",
        path.display()
    );
    Ok(())
}

struct Playback {
    shape: u32,
    auto: bool,
    looped: bool,
    volume: u32,
    ms: u64,
    delay: u64,
    show_stopped: bool,
}

// Schedule automatic movies on the slide clock. A mainSeq with onNext would consume presenter input.
fn set_timing(deck: &mut Presentation, slide: usize, clips: &[Playback]) -> Result<()> {
    if clips.is_empty() {
        return Ok(());
    }
    let original = String::from_utf8(deck.slide_xml(slide)?)?;
    let doc = roxmltree::Document::parse(&original)?;
    let timing = doc
        .root_element()
        .children()
        .find(|n| {
            n.has_tag_name((
                "http://schemas.openxmlformats.org/presentationml/2006/main",
                "timing",
            ))
        })
        .context("미디어 타이밍을 찾을 수 없습니다.")?
        .range();
    let mut media_nodes = String::new();
    let mut interactions = String::new();
    for (index, clip) in clips.iter().enumerate() {
        let id = 10 + index * 5;
        let shape = clip.shape;
        let target = format!(r#"<p:tgtEl><p:spTgt spid="{shape}"/></p:tgtEl>"#);
        let start = if clip.auto {
            clip.delay.to_string()
        } else {
            let command = format!(
                r#"<p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="{}" dur="{}" fill="hold"/>{target}</p:cBhvr></p:cmd>"#,
                id + 1,
                clip.ms
            );
            let effect = format!(
                r#"<p:par><p:cTn id="{id}" presetID="1" presetClass="mediacall" presetSubtype="0" fill="hold" nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>{command}</p:childTnLst></p:cTn></p:par>"#
            );
            interactions.push_str(&format!(r#"<p:seq concurrent="1" nextAc="seek"><p:cTn id="{}" restart="whenNotActive" nodeType="interactiveSeq"><p:stCondLst><p:cond evt="onClick" delay="0">{target}</p:cond></p:stCondLst><p:childTnLst>{effect}</p:childTnLst></p:cTn></p:seq>"#, id + 3));
            "indefinite".into()
        };
        let repeat = if clip.looped {
            r#" repeatCount="indefinite""#
        } else {
            ""
        };
        media_nodes.push_str(&format!(r#"<p:video><p:cMediaNode vol="{}" mute="{}" showWhenStopped="{}"><p:cTn id="{}" fill="hold" display="0"{repeat}><p:stCondLst><p:cond delay="{start}"/></p:stCondLst></p:cTn>{target}</p:cMediaNode></p:video>"#,
            clip.volume, u8::from(clip.volume == 0), u8::from(clip.show_stopped), id + 2));
    }
    let mut xml = original;
    xml.replace_range(timing, &format!(r#"<p:timing xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst>{media_nodes}{interactions}</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#));
    deck.replace_slide_xml(slide, &xml)?;
    Ok(())
}

pub(crate) fn build(
    project: &Project,
    cover: Cover,
    background: &[u8],
    full: Option<Recording>,
) -> Result<(Vec<u8>, ExportReport)> {
    let mut deck = Presentation::new()?;
    deck.set_slide_size(emu(cover.width), emu(cover.height))?;
    deck.add_slide(6)?;
    deck.add_picture(
        0,
        background,
        "background.png",
        Emu(0),
        Emu(0),
        Some(emu(cover.width)),
        Some(emu(cover.height)),
    )?;
    let mut report = ExportReport {
        source_scenes: cover.scenes,
        slides: 1,
        ..Default::default()
    };
    let mut clips = Vec::new();
    for font in &cover.fonts {
        match embed_font(project, &mut deck, font) {
            Ok(()) => report.embedded_fonts += 1,
            Err(reason) => report.font_notes.push(format!(
                "{} · 발표 컴퓨터에 이 글꼴이 필요합니다. {reason}",
                font.family
            )),
        }
    }
    for layer in cover.layers {
        let (index, crop) = match layer {
            Layer::Text {
                bounds,
                text,
                font,
                size,
                bold,
                italic,
                color,
                spacing,
                wrap,
            } => {
                let [x, y, w, h] = bounds.coords();
                let mut slide = deck.slide_mut(0).unwrap();
                let mut shape = slide.add_textbox(x, y, w, h)?;
                shape.set_text(&text)?;
                let mut frame = shape.text_frame().unwrap();
                frame.set_insets(Some(Emu(0)), Some(Emu(0)), Some(Emu(0)), Some(Emu(0)))?;
                frame.set_word_wrap(Some(wrap));
                frame.set_vertical_anchor(Some(TextAnchor::Center));
                frame.set_autofit_mode(Some(AutofitMode::None));
                let mut properties = CT_TextCharacterProperties::default();
                properties.font_size = Some((size * 75.0).round().clamp(100.0, 400_000.0) as i32);
                properties.spacing =
                    Some(TextPointValue::Centipoints((spacing * 75.0).round() as i32));
                properties.bold = Some(bold);
                properties.italic = Some(italic);
                let face = TextFont::new(font)?;
                properties.latin = Some(face.clone());
                properties.east_asian = Some(face);
                let [red, green, blue] = color;
                let mut fill = SolidFill::default();
                fill.color = Some(ColorChoice::srgb(RgbColor::new(red, green, blue)));
                properties.fill = Some(Fill::Solid(fill));
                frame
                    .paragraph_mut(0)
                    .unwrap()
                    .run_mut(0)
                    .context("빈 글상자입니다.")?
                    .set_properties(properties);
                report.text_boxes += 1;
                continue;
            }
            Layer::Image { bounds, src, crop } => {
                let [x, y, w, h] = bounds.coords();
                let (bytes, name) = picture(project, &src)?;
                let index = deck.slide(0).unwrap().shapes().len();
                deck.add_picture(0, &bytes, &name, x, y, Some(w), Some(h))?;
                report.images += 1;
                (index, crop)
            }
            Layer::Video {
                bounds,
                src,
                poster,
                crop,
                autoplay,
                looped,
                volume,
                duration,
            } => {
                let [x, y, w, h] = bounds.coords();
                let path = project.file(&src)?;
                check_mp4(&path)?;
                let bytes = fs::read(&path)?;
                let (poster, poster_name) = picture(project, &poster)?;
                let name = path.file_name().unwrap().to_string_lossy();
                let index = deck.slide(0).unwrap().shapes().len();
                // PDF and print viewers can omit movie objects. The still shares the original poster part.
                deck.add_picture(0, &poster, &poster_name, x, y, Some(w), Some(h))?;
                set_crop(&mut deck, index, crop)?;
                let volume = (volume.clamp(0.0, 1.0) * 100_000.0).round() as u32;
                let shape = deck
                    .add_media(
                        0,
                        MediaKind::Video,
                        MediaSourceInput::Embedded(EmbeddedMediaInput {
                            bytes: &bytes,
                            filename: &name,
                            content_type: "video/mp4",
                        }),
                        MediaPoster {
                            bytes: &poster,
                            filename: &poster_name,
                        },
                        x,
                        y,
                        w,
                        h,
                        MediaPlaybackSettings {
                            trigger: if autoplay {
                                MediaPlaybackTrigger::Automatic
                            } else {
                                MediaPlaybackTrigger::OnClick
                            },
                            looped,
                            volume,
                            show_when_stopped: true,
                            ..Default::default()
                        },
                    )?
                    .non_visual_id()
                    .context("영상 개체 ID가 없습니다.")?;
                clips.push(Playback {
                    shape,
                    auto: autoplay,
                    delay: 0,
                    show_stopped: true,
                    looped,
                    volume,
                    ms: (duration * 1000.0).round().max(1.0) as u64,
                });
                report.videos += 1;
                (index + 1, crop)
            }
        };
        set_crop(&mut deck, index, crop)?;
    }
    let cover_videos = report.videos;
    set_timing(&mut deck, 0, &clips)?;
    let size = [emu(cover.width), emu(cover.height)];
    if let Some(full) = full {
        report.motion_notes = full.notes;
        let count = full.slides.len();
        for _ in 0..count {
            deck.add_slide(6)?;
        }
        if count > 0 {
            navigation(
                &mut deck,
                0,
                size,
                full.cover_auto,
                clips.iter().all(|c| c.auto),
                false,
            )?;
        }
        for (i, scene) in full.slides.into_iter().enumerate() {
            let slide = i + 1;
            deck.add_picture(
                slide,
                &scene.entry.first_frame,
                "preview.jpg",
                Emu(0),
                Emu(0),
                Some(size[0]),
                Some(size[1]),
            )?;
            let mut playback = Vec::new();
            if let Some(track) = add_clip(&mut deck, slide, &scene.entry, size, 0, false)? {
                playback.push(track);
            }
            // Keep the entry's last playing frame underneath until the repeat is ready.
            if let Some(repeat) = &scene.repeat
                && let Some(track) =
                    add_clip(&mut deck, slide, repeat, size, scene.entry.ms, !scene.auto)?
            {
                playback.push(track);
            }
            report.videos += playback.len();
            deck.set_notes_text(slide, &scene.notes)?;
            set_timing(&mut deck, slide, &playback)?;
            let duration = scene.entry.ms + scene.repeat.as_ref().map_or(0, |c| c.ms);
            navigation(
                &mut deck,
                slide,
                size,
                scene.auto.then_some(duration),
                true,
                slide == count,
            )?;
            report.slides += 1;
        }
    }
    let issues = deck.validate();
    ensure!(
        issues.is_empty(),
        "PowerPoint 내부 참조 검사 실패. {issues:?}"
    );
    let bytes = deck.to_bytes()?;
    let reopened = Presentation::from_bytes(&bytes)?;
    ensure!(
        reopened.len() == report.slides
            && reopened.media(0)?.len() == cover_videos
            && (0..reopened.len())
                .map(|i| reopened.media(i).map(|m| m.len()))
                .collect::<rpptx::Result<Vec<_>>>()?
                .iter()
                .sum::<usize>()
                == report.videos,
        "저장한 슬라이드와 미디어 개수가 일치하지 않습니다."
    );
    Ok((bytes, report))
}

fn add_clip(
    deck: &mut Presentation,
    slide: usize,
    clip: &Clip,
    size: [Emu; 2],
    delay: u64,
    looped: bool,
) -> Result<Option<Playback>> {
    let Some(file) = &clip.file else {
        return Ok(None);
    };
    let movie = fs::read(file)?;
    let show_stopped = delay == 0;
    let poster = if show_stopped {
        MediaPoster {
            bytes: &clip.first_frame,
            filename: "preview.jpg",
        }
    } else {
        // Some players paint the poster before they apply the delayed video's start condition.
        MediaPoster {
            bytes: include_bytes!("transparent.png"),
            filename: "transparent.png",
        }
    };
    let shape = deck
        .add_media(
            slide,
            MediaKind::Video,
            MediaSourceInput::Embedded(EmbeddedMediaInput {
                bytes: &movie,
                filename: "scene.mp4",
                content_type: "video/mp4",
            }),
            poster,
            Emu(0),
            Emu(0),
            size[0],
            size[1],
            MediaPlaybackSettings {
                trigger: MediaPlaybackTrigger::Automatic,
                looped,
                volume: 100000,
                show_when_stopped: show_stopped,
                ..Default::default()
            },
        )?
        .non_visual_id()
        .context("녹화한 영상 개체의 ID가 없습니다.")?;
    Ok(Some(Playback {
        shape,
        auto: true,
        looped,
        volume: 100000,
        ms: clip.ms,
        delay,
        show_stopped,
    }))
}

fn navigation(
    deck: &mut Presentation,
    slide: usize,
    size: [Emu; 2],
    auto: Option<u64>,
    clickable: bool,
    last: bool,
) -> Result<()> {
    let mut xml = String::from_utf8(deck.slide_xml(slide)?)?;
    {
        let doc = roxmltree::Document::parse(&xml)?;
        let position = doc
            .root_element()
            .children()
            .find(|n| n.is_element() && matches!(n.tag_name().name(), "timing" | "extLst"))
            .map(|n| n.range().start)
            .or_else(|| xml.rfind("</p:sld>"))
            .context("슬라이드 끝을 읽을 수 없습니다.")?;
        let timer = auto
            .map(|ms| format!(r#" advTm="{ms}""#))
            .unwrap_or_default();
        xml.insert_str(position, &format!(r#"<p:transition advClick="1"{timer}/>"#));
    }
    if !clickable {
        deck.replace_slide_xml(slide, &xml)?;
        return Ok(());
    }
    let max = {
        let doc = roxmltree::Document::parse(&xml)?;
        let max = doc
            .descendants()
            .filter(|n| {
                n.has_tag_name((
                    "http://schemas.openxmlformats.org/presentationml/2006/main",
                    "cNvPr",
                ))
            })
            .filter_map(|n| n.attribute("id")?.parse::<u32>().ok())
            .max()
            .unwrap_or(1);
        let [Emu(w), Emu(h)] = size;
        let left = w * 12 / 100;
        let mut links = String::new();
        for (id, x, width, name) in [
            (max + 1, 0, left, "이전"),
            (max + 2, left, w - left, "다음"),
        ] {
            links.push_str(&format!(r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="0"/><a:ext cx="{width}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"><a:alpha val="0"/></a:srgbClr></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#));
        }
        let pos = xml
            .rfind("</p:spTree>")
            .context("슬라이드 도형 목록이 없습니다.")?;
        xml.insert_str(pos, &links);
        max
    };
    deck.replace_slide_xml(slide, &xml)?;
    deck.set_shape_target_slide(slide, max + 1, Some(slide.saturating_sub(1)))
        .context("이전 장으로 가는 링크를 만들 수 없습니다.")?;
    if !last {
        deck.set_shape_target_slide(slide, max + 2, Some(slide + 1))
            .context("다음 장으로 가는 링크를 만들 수 없습니다.")?;
    }
    Ok(())
}
