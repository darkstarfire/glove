# Run from crates/editor. Generates tests/docs/src/35-long-100-tables-images.fodt from 34's styles: ~100 pages with a
# table and an image on each page (task 8.2: the 100-page document with tables and images).
import base64, io, sys
from PIL import Image, ImageDraw
units = int(sys.argv[1]) if len(sys.argv) > 1 else 172
src = open('tests/docs/src/34-long-100-pages.fodt').read()
def image(u):
    # Each image differs (its number drawn on it), as in a real document.
    im = Image.new('RGB', (240, 160), 'white')
    d = ImageDraw.Draw(im)
    for y in range(160):
        d.line([(0, y), (239, y)], fill=(40 + y // 2, 90 + y // 3, 170))
    d.ellipse([60, 30, 180, 130], fill=(250, 200, 60), outline=(120, 60, 0), width=3)
    d.text((100, 70), str(u), fill=(0, 0, 0))
    buf = io.BytesIO(); im.save(buf, 'PNG', optimize=True)
    return base64.b64encode(buf.getvalue()).decode()
auto_extra = ('<style:style style:name="Tb" style:family="table"><style:table-properties style:width="17cm" table:align="margins"/></style:style>'
    '<style:style style:name="TbC" style:family="table-cell"><style:table-cell-properties fo:padding="0.1cm" fo:border="0.5pt solid #000000"/></style:style>'
    '<style:style style:name="fr1" style:family="graphic"><style:graphic-properties style:vertical-pos="top" style:vertical-rel="baseline"/></style:style>')
src = src.replace('</office:automatic-styles>', auto_extra + '</office:automatic-styles>', 1)
i = src.index('<office:text>') + len('<office:text>'); j = src.index('</office:text>')
body = []
text = 'O Glove guarda a formatação do documento ao abrir e ao salvar, sem perder nada pelo caminho. '
for u in range(1, units + 1):
    body.append(f'<text:h text:style-name="Heading_20_2" text:outline-level="2">Seção {u}</text:h>')
    body.append(f'<text:p text:style-name="Text_20_body">{text * 3}Parágrafo {u}.1.</text:p>')
    rows = ''.join('<table:table-row>' + ''.join(f'<table:table-cell table:style-name="TbC" office:value-type="string"><text:p text:style-name="Standard">L{r}C{c} da tabela {u}</text:p></table:table-cell>' for c in range(1, 5)) + '</table:table-row>' for r in range(1, 6))
    body.append(f'<table:table table:name="Tabela{u}" table:style-name="Tb"><table:table-column table:number-columns-repeated="4"/>{rows}</table:table>')
    body.append(f'<text:p text:style-name="Text_20_body"><draw:frame draw:style-name="fr1" draw:name="Imagem{u}" text:anchor-type="as-char" svg:width="6cm" svg:height="4cm" draw:z-index="0"><draw:image><office:binary-data>{image(u)}</office:binary-data></draw:image></draw:frame></text:p>')
    body.append(f'<text:p text:style-name="Text_20_body">{text * 2}Parágrafo {u}.2.</text:p>')
out = src[:i] + '\n' + ''.join(body) + '\n' + src[j:]
open('tests/docs/src/35-long-100-tables-images.fodt', 'w').write(out)
print(len(out))
