"""Build a four-slide Office content-add-in host from Microsoft's dev template."""
from pathlib import Path
import re
import uuid
import zipfile
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parent
out = root / 'online'
out.mkdir(exist_ok=True)
base = 'https://ai-interactive-lab.turboguy36.workers.dev'
demos = [('population', '14 · 인구 피라미드'), ('comparison', '15 · 이미지 비교'),
         ('f1', '16 · 3D 레이스카'), ('galton', '17 · 갈톤 보드')]
template = root / 'node_modules/office-addin-dev-settings/templates/PowerPointPresentationWithContent.pptx'
with zipfile.ZipFile(template) as archive:
    parts = {name: archive.read(name) for name in archive.namelist()}
def read(name): return parts[name].decode('utf-8-sig')
slide = read('ppt/slides/slide.xml')
# Remove empty template placeholders; make the content surface fill the 16:9 slide.
slide = re.sub(r'<p:sp>.*?</p:sp>', '', slide)
slide = slide.replace('cx="3810000" cy="3810000"', 'cx="12192000" cy="6858000"')
rels = read('ppt/slides/_rels/slide.xml.rels')
extension = read('ppt/slides/udata/data.xml')
presentation = read('ppt/presentation.xml')
presentation_rels = read('ppt/_rels/presentation.xml.rels')
types = read('[Content_Types].xml')
ids, new_rels, new_types = [], [], []
for n, (slug, title) in enumerate(demos, 1):
    guid = str(uuid.uuid5(uuid.NAMESPACE_URL, base + '/' + slug))
    manifest = f'''<?xml version="1.0" encoding="UTF-8"?>
<OfficeApp xmlns="http://schemas.microsoft.com/office/appforoffice/1.1" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:type="ContentApp">
 <Id>{guid}</Id><Version>1.0.0.0</Version><ProviderName>AI 자동화 실습</ProviderName><DefaultLocale>ko-KR</DefaultLocale>
 <DisplayName DefaultValue="{title}"/><Description DefaultValue="Cloudflare 공개 실습 · 로컬 서버 없이 사용하는 PowerPoint 콘텐츠 추가 기능"/>
 <IconUrl DefaultValue="{base}/icon.png"/><SupportUrl DefaultValue="{base}/"/>
 <Hosts><Host Name="Presentation"/></Hosts>
 <DefaultSettings><SourceLocation DefaultValue="{base}/{slug}?embed=1"/><RequestedWidth>960</RequestedWidth><RequestedHeight>540</RequestedHeight></DefaultSettings>
 <Permissions>Restricted</Permissions><AllowSnapshot>true</AllowSnapshot>
</OfficeApp>'''
    ET.fromstring(manifest)
    (out / f'{slug}.xml').write_text(manifest, encoding='utf-8')
    parts[f'ppt/slides/slide{n}.xml'] = slide.replace('<p:cSld>', f'<p:cSld name="{title}">').replace('name="OfficeApp 0"', f'name="{title}"').encode()
    parts[f'ppt/slides/_rels/slide{n}.xml.rels'] = rels.replace('/ppt/slides/udata/data.xml', f'/ppt/slides/udata/data{n}.xml').encode()
    parts[f'ppt/slides/udata/data{n}.xml'] = extension.replace('00000000-0000-0000-0000-000000000000', guid).encode()
    # Mirror any snapshot relationship supplied by the official template.
    if 'ppt/slides/udata/_rels/data.xml.rels' in parts:
        parts[f'ppt/slides/udata/_rels/data{n}.xml.rels'] = parts['ppt/slides/udata/_rels/data.xml.rels']
    ids.append(f'<p:sldId id="{255+n}" r:id="demo{n}"/>')
    new_rels.append(f'<Relationship Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="/ppt/slides/slide{n}.xml" Id="demo{n}"/>')
    new_types.extend([f'<Override PartName="/ppt/slides/slide{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>', f'<Override PartName="/ppt/slides/udata/data{n}.xml" ContentType="application/vnd.ms-office.webextension+xml"/>'])
parts['ppt/presentation.xml'] = re.sub(r'<p:sldIdLst>.*?</p:sldIdLst>', '<p:sldIdLst>'+''.join(ids)+'</p:sldIdLst>', presentation).encode()
presentation_rels = re.sub(r'<Relationship[^>]*Target="/ppt/slides/slide.xml"[^>]*/>', '', presentation_rels)
parts['ppt/_rels/presentation.xml.rels'] = presentation_rels.replace('</Relationships>', ''.join(new_rels)+'</Relationships>').encode()
parts['[Content_Types].xml'] = types.replace('</Types>', ''.join(new_types)+'</Types>').encode()
for name, data in parts.items():
    if name.endswith(('.xml', '.rels')) or name == '[Content_Types].xml': ET.fromstring(data)
output = out / 'AI-Interactive-Lab.pptx'
if output.exists():
    raise FileExistsError(f'Protecting existing presentation: {output}')
with zipfile.ZipFile(output, 'w', zipfile.ZIP_DEFLATED) as archive:
    for name, data in parts.items(): archive.writestr(name, data)
print('Built four online manifests and AI-Interactive-Lab.pptx')
