use anyhow::{Context, Result, ensure};
use percent_encoding::percent_decode_str;
use std::path::{Component, Path, PathBuf};
use url::Url;

const ORIGIN: &str = "http://slides.invalid/";

#[derive(Clone)]
pub(crate) struct Project {
    pub root: PathBuf,
    pub entry: Url,
}

impl Project {
    pub fn open(html: &Path, root: Option<&Path>) -> Result<Self> {
        let html = html
            .canonicalize()
            .with_context(|| format!("HTML 파일을 찾을 수 없습니다. {}", html.display()))?;
        ensure!(
            html.is_file()
                && html.extension().is_some_and(
                    |ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm")
                ),
            "시작 파일로 .html 또는 .htm 파일을 선택하세요."
        );
        let root = root
            .unwrap_or_else(|| html.parent().unwrap())
            .canonicalize()
            .context("프로젝트 폴더를 열 수 없습니다.")?;
        ensure!(root.is_dir(), "프로젝트 루트로 폴더를 선택하세요.");
        let relative = html
            .strip_prefix(&root)
            .context("HTML이 선택한 프로젝트 폴더 밖에 있습니다.")?;
        let mut entry = Url::parse(ORIGIN)?;
        {
            let mut segments = entry.path_segments_mut().unwrap();
            for part in relative.components() {
                segments.push(
                    part.as_os_str()
                        .to_str()
                        .context("UTF-8 파일 이름이 필요합니다.")?,
                );
            }
        }
        Ok(Self { root, entry })
    }

    pub fn file(&self, address: &str) -> Result<PathBuf> {
        let url = Url::parse(address)?;
        ensure!(
            url.origin() == self.entry.origin(),
            "로컬 프로젝트에 없는 주소입니다. {url}"
        );
        let mut candidate = self.root.clone();
        for encoded in url.path_segments().context("잘못된 파일 주소입니다.")? {
            let segment = percent_decode_str(encoded).decode_utf8()?;
            if segment.is_empty() {
                continue;
            }
            ensure!(
                matches!(
                    Path::new(segment.as_ref()).components().next(),
                    Some(Component::Normal(_))
                ) && !segment.contains(['/', '\\', ':', '\0']),
                "허용되지 않은 파일 경로입니다. {url}"
            );
            candidate.push(segment.as_ref());
        }
        let path = candidate.canonicalize().with_context(|| format!("파일을 찾을 수 없습니다. {}\n이미지·영상이 들어 있는 공통 상위 폴더를 프로젝트로 선택하세요.", candidate.display()))?;
        ensure!(
            path.starts_with(&self.root) && path.is_file(),
            "선택한 폴더 안의 파일만 사용할 수 있습니다. {}",
            candidate.display()
        );
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn resolves_encoded_names_and_rejects_external_paths() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let html = dir.path().join("발표 #1.html");
        fs::write(&html, "")?;
        let project = Project::open(&html, None)?;
        assert_eq!(project.file(project.entry.as_str())?, html.canonicalize()?);
        for path in [
            "https://example.com/a",
            "file:///a",
            "http://slides.invalid/a%2Fb",
            "http://slides.invalid/C%3A%5Cfoo",
        ] {
            assert!(project.file(path).is_err());
        }
        #[cfg(unix)]
        {
            let outside = tempfile::NamedTempFile::new()?;
            std::os::unix::fs::symlink(outside.path(), dir.path().join("link"))?;
            assert!(project.file("http://slides.invalid/link").is_err());
        }
        Ok(())
    }
}
