로컬 HTML 발표를 PowerPoint 파일로 저장하는 데스크톱 앱입니다.

## 다운로드

- **Windows 10·11 (Intel/AMD 64비트)**: `windows-x64-setup.exe`를 설치하세요. 설치 없이 사용하려면 `windows-x64-portable.zip`을 모두 풀고 `HTML to PowerPoint.exe`를 실행하세요.
- **macOS (Intel / Apple Silicon 공용)**: `macos-universal.zip`을 풀고 `HTML to PowerPoint.app`을 응용 프로그램 폴더로 옮겨 실행하세요.
- `SHA256SUMS.txt`에는 다운로드 파일의 SHA-256 체크섬이 있습니다.

## 실행 준비

두 운영체제 모두 Chrome 또는 Chromium 기반 Edge가 필요합니다.

Windows 배포본에는 FFmpeg와 ffprobe가 포함됩니다. 설치 프로그램은 필요한 경우 WebView2 Runtime을 다운로드합니다. 포터블 버전도 WebView2 Runtime이 필요합니다.

Mac에서 전체 발표 또는 동영상이 포함된 표지를 변환하려면 FFmpeg와 ffprobe를 먼저 설치하세요. Homebrew 사용자는 `brew install ffmpeg`로 설치할 수 있습니다.

이 배포본에는 Windows 코드 서명과 Apple Developer ID 서명·공증이 없습니다. 다운로드한 앱을 처음 열 때 운영체제에서 확인 메시지가 표시되거나 실행이 차단될 수 있습니다. Mac에서는 출처를 확인한 뒤 시스템 설정 → 개인정보 보호 및 보안에서 해당 앱의 실행을 허용하세요.

## 사용 방법

앱에서 시작 HTML을 고르고, 필요한 자료가 모두 들어 있는 폴더를 선택한 다음 **전체 발표** 또는 **표지만**을 골라 **PPTX로 저장**을 누르세요.

소스 코드는 MIT 또는 Apache-2.0으로 제공됩니다. Windows에 포함된 FFmpeg·x264의 라이선스와 소스는 배포본의 `third-party` 폴더에 있습니다.
