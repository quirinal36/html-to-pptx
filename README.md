# HTML to PowerPoint

로컬 HTML 발표를 오프라인에서 재생할 수 있는 PPTX로 저장하는 Rust 변환기다. 표지에서는 제목과 그림을 수정할 수 있고, 이후 장면에서는 원본 발표의 움직임과 클릭 순서를 재생한다. Tauri 데스크톱 앱과 명령행 프로그램이 같은 변환 코드를 사용한다.

## 데스크톱 앱

Windows 설치 파일·포터블 ZIP과 Intel/Apple Silicon 공용 Mac 앱은 [GitHub Releases](https://github.com/quirinal36/html-to-pptx/releases/latest)에서 받는다. Mac 앱은 Apple 공증이 없는 배포본이며, 전체 발표 변환에는 FFmpeg를 별도 설치한다.

1. Windows 10·11의 Intel·AMD 64비트 PC에서는 `dist/windows-x64`의 **-setup.exe**를 실행하고 시작 메뉴에서 **HTML to PowerPoint**를 연다. 설치 없이 쓰려면 **-portable.zip**을 폴더에 모두 푼 뒤 **HTML to PowerPoint.exe**를 실행한다. Mac에서는 배포 폴더의 **HTML to PowerPoint.app**을 연다.
2. **파일 선택**에서 시작 HTML을 고른다. 사진·영상이 형제 또는 상위 폴더에 있다면 **폴더 선택**에서 모든 자료가 들어 있는 공통 상위 폴더를 고른다.
3. **전체 발표** 또는 **표지만**을 고른 뒤 **PPTX로 저장**을 누른다. 현재 녹화 중인 원본 장 번호와 클릭 단계가 표시된다. 결과에서 원본 장 수와 생성된 슬라이드 수를 확인할 수 있다. 파일을 찾지 못했을 때는 표시된 경로를 확인하고 프로젝트 폴더를 바꿔 다시 저장한다.

변환하는 컴퓨터에는 Chrome 또는 Chromium 기반 Edge가 필요하다. Windows 배포본에는 동영상과 소리를 처리하는 FFmpeg와 ffprobe가 들어 있다. 설치본은 앱 창을 표시하는 Microsoft Edge WebView2 Runtime이 없으면 인터넷으로 내려받는다. 포터블판도 같은 런타임을 사용한다. Mac에서는 전체 발표를 변환하거나 동영상이 있는 표지를 저장할 때 FFmpeg와 ffprobe를 설치한다. 앱은 별도 브라우저 프로필로 로컬 자료를 읽으며 발표할 컴퓨터에는 완성한 PPTX만 복사하면 된다. [Microsoft WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)

## 이 프로젝트로 실행하기

현재 작업 폴더가 이 README가 있는 디렉터리일 때, 아래 명령은 박람회 발표 전체를 변환한다.

~~~sh
cargo run --locked --release -- \
  "../../LandingLetscoding/output/expo-talk/index.html" \
  --root "../../LandingLetscoding" \
  --full --output "expo-talk-full.pptx"
~~~

Mac 배포본의 명령행 프로그램을 쓰려면 위 명령의 첫 줄에서 Cargo 호출을 `./dist/html-to-pptx`로 바꾼다. 명령행에서 `--full`을 생략하면 이전 버전처럼 표지 한 장을 저장한다. 기본값은 기존 결과를 보호한다. 교체할 때만 `--replace`를 지정한다. 브라우저 실행 경로는 `--chrome` 또는 `CHROME` 환경 변수로, FFmpeg와 ffprobe 경로는 각각 `FFMPEG`와 `FFPROBE` 환경 변수로 지정할 수 있다.

## 전체 발표의 재생 방식

변환기는 1280×720 브라우저 뷰포트에서 원본 HTML을 열고 오른쪽 방향키를 보낸다. 키로 진행하지 않는 발표에서는 화면 오른쪽의 클릭을 시도한다. 장면은 바깥쪽 `section`을 기준으로 찾고, 활성 클래스·장 번호·숫자 해시를 읽는다. 단순히 세로로 늘어선 섹션은 다음 위치로 스크롤한다.

- **슬라이드 전환과 등장 효과**는 원본 브라우저에서 30fps로 렌더링해 H.264 영상으로 내장한다. PowerPoint에서 해당 장을 열면 영상의 첫 프레임이 먼저 보이고 재생이 자동으로 시작된다. 오른쪽 방향키는 원본의 다음 클릭 단계나 다음 장으로 진행한다. 타이머, CSS 애니메이션, Web Animations API 및 영상의 재생 위치를 프레임별로 맞춘다. 움직임이 없는 단계는 정지 그림 한 장으로 저장한다. 장면의 텍스트는 발표자 노트에서도 읽을 수 있다.
- **발표자 클릭**으로 같은 장의 내용이 더 나타나면 PPTX에 슬라이드를 한 장 추가한다. 원본이 시간에 따라 다음 장으로 넘어가면 PowerPoint에 자동 전환 시간을 지정한다. 클릭은 도입 연출이 끝난 상태에서 기록한다. 박람회 4장에서 첫 3.2초 안에 눌러 사진으로 바로 건너뛰는 조작은 현재 PPTX에서 재현되지 않는다. 슬라이드 쇼에서는 오른쪽 방향키나 화면 오른쪽 클릭으로 진행하고 왼쪽 방향키로 되돌아갈 수 있다.
- **서로 다른 속도의 반복 효과**는 공통 주기가 60초 이내일 때 그 주기로 녹화한다. 공통 주기가 더 길면 대표 구간을 반복하며, 해당 장 번호와 반복 길이를 변환 결과에 표시한다. 반복이 시작될 때 일부 요소의 위치나 밝기가 달라질 수 있다.
- **소리**는 로컬 `<audio>`와 `<video>`의 재생 시작·정지, 위치, 음소거와 음량을 따라 AAC로 합성한다. Web Audio API에서 직접 생성하는 소리와 마이크 입력은 지원 범위 밖이다.
- **적용 범위**는 정해진 순서로 진행하는 로컬 발표다. 게임·임의 입력·분기 링크를 다시 조작하거나 녹화된 화면의 개별 문구를 수정하려면 원본 HTML에서 고친 뒤 다시 변환한다. 도입·반복 각각 최대 180초, 원본 한 장당 클릭 단계 최대 32개이며, 초과하면 해당 장을 표시하고 저장을 중단한다. 클릭 전환의 시작 프레임은 변환 시점의 원본 재생 위치다. 재생 길이를 알려 주는 타이머나 애니메이션 없이 캔버스·WebGL에 직접 그리는 효과, 애니메이션 GIF의 프레임 동기화는 지원 범위 밖이다.

## 편집 가능한 표지

- **글자와 그림**은 브라우저에서 표시된 위치와 크기로 추출한다. 슬라이드 밖에서 겹쳐지는 제목과 아이콘도 포함한다. JPG와 PNG는 원본 파일을 사용하고 다른 그림 형식은 브라우저가 해석한 PNG로 저장한다. CSS 배경과 장식은 한 장의 배경 그림으로 저장한다.
- **동영상**은 H.264 MP4와 무음 또는 AAC 오디오를 지원한다. 영상을 재인코딩 없이 내장하고, HTML의 자동·클릭 시작, 반복, 음량과 자르기를 기록한다. 포스터가 지정돼 있으면 그 사진을, 없으면 동영상 프레임을 사용한다. 인쇄용 정지 그림도 같은 위치에 넣는다.
- **웹폰트**는 첫 장에서 사용한 로컬 TTF·OTF·WOFF2 중 같은 폴더에 SIL Open Font License 1.1 고지가 있고 편집용 내장을 허용한 글꼴을 포함한다. 내장할 수 없는 글꼴은 결과에 이름과 이유를 표시한다. 원본이 일부 글자만 실은 웹폰트라면, 새로 입력하는 글자는 발표 컴퓨터의 대체 글꼴로 표시될 수 있다.
- **입력**은 로컬 프로젝트 폴더와 그 안의 HTML이다. 선택한 폴더 밖의 파일이나 인터넷에만 있는 자료가 필요하면 해당 자료를 로컬 프로젝트에 모은다.

## 개발 및 검증

Rust 1.93 이상과 데스크톱 UI 빌드용 Node.js 22.12 이상을 사용한다. Windows에서 데스크톱 앱을 빌드하려면 Microsoft C++ Build Tools와 WebView2가 필요하다. [Tauri 환경 준비](https://v2.tauri.app/start/prerequisites/)

~~~sh
cargo test --locked
# Chromium, ffmpeg, ffprobe를 사용하는 실제 변환 및 실패 복구 시험
cargo test --locked -- --include-ignored
cd desktop
npm ci
npm run tauri dev
~~~

Mac용 로컬 서명 앱은 `desktop` 폴더에서 `npm run tauri build -- --bundles app`으로 만든다. macOS에서 Windows x64 설치본과 포터블 ZIP을 다시 만들려면 Rust·Node.js·Python 3과 `brew install nsis make nasm pkgconf sevenzip`가 필요하다. 이 디렉터리에서 `./scripts/build-windows-x64.sh`를 실행하면 도구와 소스의 SHA-256을 검사하고 `dist/windows-x64`에 두 파일을 만든다. Windows에서 직접 개발할 때는 `desktop` 폴더에서 `npm run tauri dev`를 실행하고 FFmpeg와 ffprobe를 PATH에 둔다.

Rust 코어의 시작점은 `src/lib.rs`, 브라우저에서 표지를 추출하는 코드는 `src/cover.js`, 시간과 입력을 제어하는 코드는 `src/motion.js`, 녹화·인코딩은 `src/motion.rs`, PowerPoint 작성 코드는 `src/powerpoint.rs`다.

실제 PowerPoint의 슬라이드 쇼에서는 발표 시작 시 표지 영상이 자동 반복되는지, 음소거와 영상 위 제목이 유지되는지, 영상과 제목을 각각 선택해 편집할 수 있는지를 확인한다. 이 확인은 파일 형식 검사와 별도다.

## GitHub Releases 배포

버전은 루트와 데스크톱의 Cargo.toml, desktop/package.json·package-lock.json, desktop/src-tauri/tauri.conf.json 및 Cargo.lock에서 함께 관리한다. 해당 버전과 일치하는 `v0.2.1` 형태의 태그를 push하면 `.github/workflows/release.yml`이 Windows x64와 macOS 범용 앱을 빌드한다. 두 빌드가 모두 성공하면 설치 파일, ZIP 및 SHA-256 체크섬을 Release에 공개한다. 수동 workflow 실행은 파일 검증용이며 Release를 게시하지 않는다.

Mac 범용 앱만 로컬에서 만들려면 macOS에서 `sh scripts/build-macos-universal.sh`를 실행한다.

## 라이선스

이 프로젝트의 코드는 다음 두 라이선스 중 하나를 골라 사용할 수 있다.

- Apache License 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

별도로 밝히지 않는 한, 이 프로젝트에 기여하려고 제출한 내용은 Apache-2.0 정의에 따라 추가 조건 없이 위 이중 라이선스로 제공되는 것으로 본다.

Windows 배포본에 함께 들어 있는 FFmpeg와 x264는 GPLv2 이상으로 배포된다. 해당 라이선스 전문과 소스는 배포본의 `third-party` 폴더에 있다.
