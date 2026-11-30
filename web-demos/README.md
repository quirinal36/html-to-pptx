# AI 자동화 실습 공개 사이트

배포 주소: https://ai-interactive-lab.turboguy36.workers.dev/

Cloudflare Workers Static Assets에 Aside 대시보드에서 ZIP 직접 업로드로 배포했습니다. 서버 함수와 데이터베이스 없이 정적 파일만 제공합니다.

| 원본 페이지 | 실습 | 개별 주소 |
| --- | --- | --- |
| 14 | 인구 피라미드 | /population |
| 15 | 이미지 비교 | /comparison |
| 16 | 3D 레이스카 | /f1 |
| 17 | 갈톤 보드 | /galton |

모든 페이지는 기본으로 메뉴와 안내 없이 브라우저 표시 영역 전체에 맞춰집니다. 16:9 비율을 유지하므로 화면 비율에 따라 여백이 생길 수 있습니다. 일반 웹페이지에서는 조작 컨트롤에 초점이 없을 때 좌우 방향키로 다른 실습으로 이동할 수 있습니다.

PowerPoint 추가 기능에서 사용할 때는 `?embed=1`을 붙입니다. 이 옵션은 Office 초기화 코드를 불러오고 페이지 이동 단축키를 끕니다. 예: https://ai-interactive-lab.turboguy36.workers.dev/population?embed=1
이 URL을 PowerPoint 콘텐츠 추가 기능의 SourceLocation으로 사용하면 로컬 서버가 필요 없습니다. PowerPoint 등록 파일과 PowerPoint 내부 동작은 별도 확인 대상입니다.

## 다시 만들기

프로젝트 루트에서 `node web-demos/build.cjs`를 실행합니다. 원본 `AI자동화실습/index.html`의 인구 피라미드·이미지 비교 함수와 스타일, 관련 자산을 읽어 `dist/`에 생성합니다. 공개용 메뉴와 초기화·주소 연결은 `app.js`에서 관리합니다.

PowerShell에서 `Compress-Archive -Path 'web-demos/dist/*' -DestinationPath 'web-demos/ai-interactive-lab.zip' -Force`로 ZIP을 만들고 Cloudflare의 `ai-interactive-lab` → 새 배포에서 업로드합니다. ZIP의 최상위에 index.html이 있어야 합니다.

## 확인한 동작

- 인구 피라미드: 2072년으로 이동했을 때 인구수와 65세 이상 비율 47.7% 갱신.
- 이미지 비교: 꾸민 사진 버튼으로 원본 0%, 꾸민 사진 100% 전환 및 이미지 표시.
- 레이스카: WebGL 모델 표시와 위쪽 시점 버튼 동작.
- 갈톤 보드: 20개 실험에서 투입·도착 20개 완료 및 평균·분산 표시.
- 삽입용 인구 피라미드 전체 화면 표시.
- 개별 페이지와 주요 이미지·라이브러리 HTTP 200 응답.

원본 HTML과 기존 Cloudflare 사이트는 수정하지 않았습니다. 이 배포에는 다른 원본 페이지, 제작 메모, API 실습 페이지를 넣지 않았습니다.
