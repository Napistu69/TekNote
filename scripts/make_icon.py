# Regenerates assets/icon.png (then: npx tauri icon assets/icon.png -o src-tauri/icons)
# Gold sticky note + ember pen on a dark warm glass tile. Pillow only.
from PIL import Image, ImageDraw, ImageFilter
import math, os
S = 2048
def lerp(a,b,t): return tuple(int(a[i]+(b[i]-a[i])*t) for i in range(len(a)))
img = Image.new("RGBA", (S,S), (0,0,0,0))
# tile gradient
tile = Image.new("RGBA", (S,S))
td = ImageDraw.Draw(tile)
for y in range(S):
    t = y/S
    c = lerp((70,32,22,255),(18,10,9,255), t**0.9)
    td.line([(0,y),(S,y)], fill=c)
# warm radial glow bottom-left (ember)
glow = Image.new("RGBA",(S,S),(0,0,0,0)); gd = ImageDraw.Draw(glow)
gd.ellipse([-400,1100,1300,2600], fill=(229,87,59,110))
glow = glow.filter(ImageFilter.GaussianBlur(220))
tile = Image.alpha_composite(tile, glow)
mask = Image.new("L",(S,S),0); ImageDraw.Draw(mask).rounded_rectangle([64,64,S-64,S-64], radius=420, fill=255)
img.paste(tile,(0,0),mask)
# glass highlight band
hl = Image.new("RGBA",(S,S),(0,0,0,0)); hd = ImageDraw.Draw(hl)
for yy in range(64, S//2):
    a = int(30*(1-(yy-64)/(S//2-64))**1.5)
    hd.line([(64,yy),(S-64,yy)], fill=(255,235,200,a))
hlm = Image.new("L",(S,S),0); ImageDraw.Draw(hlm).rounded_rectangle([64,64,S-64,S-64], radius=420, fill=255)
img = Image.composite(Image.alpha_composite(img, hl), img, hlm)
d = ImageDraw.Draw(img)
d.rounded_rectangle([64,64,S-64,S-64], radius=420, outline=(217,164,65,120), width=10)

# sticky note layer (drawn unrotated, then rotated)
N = 1180
note = Image.new("RGBA",(N+200,N+200),(0,0,0,0))
nd = ImageDraw.Draw(note)
o = 100; f = 230  # fold size
poly = [(o,o),(o+N,o),(o+N,o+N-f),(o+N-f,o+N),(o,o+N)]
# gradient fill via mask
grad = Image.new("RGBA", note.size)
gdraw = ImageDraw.Draw(grad)
for y in range(note.size[1]):
    gdraw.line([(0,y),(note.size[0],y)], fill=lerp((246,206,112,255),(217,164,65,255), y/note.size[1]))
pm = Image.new("L", note.size, 0); ImageDraw.Draw(pm).polygon(poly, fill=255)
note.paste(grad,(0,0),pm)
nd.polygon([(o+N,o+N-f),(o+N-f,o+N),(o+N-f+20,o+N-f+20)], fill=(168,118,40,255))
for i,yy in enumerate([o+330,o+520,o+710]):
    w = N-260 if i<2 else N-520
    nd.rounded_rectangle([o+130,yy,o+130+w,yy+34], radius=17, fill=(150,100,30,150))
nd.rounded_rectangle([o+130,o+150,o+130+520,o+150+60], radius=30, fill=(120,70,20,190))
note = note.rotate(7, resample=Image.BICUBIC, expand=True)
# shadow
sh = Image.new("RGBA", note.size, (0,0,0,0))
sh.paste((0,0,0,170), (0,0), note.split()[3])
sh = sh.filter(ImageFilter.GaussianBlur(40))
nx, ny = 300, 330
img.alpha_composite(sh, (nx+30, ny+60))
img.alpha_composite(note, (nx, ny))

# ember pen
L = 1500; W = 150
pen = Image.new("RGBA",(L+200, W+200),(0,0,0,0)); pd = ImageDraw.Draw(pen)
y0 = 100
pd.rounded_rectangle([300,y0,L+100,y0+W], radius=W//2, fill=(229,87,59,255))
pd.rounded_rectangle([300,y0+18,L+80,y0+52], radius=17, fill=(255,150,110,150))
pd.rectangle([300,y0,420,y0+W], fill=(217,164,65,255))
pd.rectangle([1250,y0,1300,y0+W], fill=(217,164,65,255))
pd.polygon([(300,y0),(300,y0+W),(110,y0+W//2)], fill=(245,205,130,255))
pd.polygon([(170,y0+W//2-28),(170,y0+W//2+28),(110,y0+W//2)], fill=(40,22,16,255))
pen = pen.rotate(-48+180, resample=Image.BICUBIC, expand=True)
psh = Image.new("RGBA", pen.size, (0,0,0,0)); psh.paste((0,0,0,160),(0,0),pen.split()[3]); psh = psh.filter(ImageFilter.GaussianBlur(30))
px, py_ = 640, 360
img.alpha_composite(psh,(px+30,py_+50))
img.alpha_composite(pen,(px,py_))
# re-clip to tile
final = Image.new("RGBA",(S,S),(0,0,0,0)); final.paste(img,(0,0),mask)
final = final.resize((1024,1024), Image.LANCZOS)
os.makedirs("assets", exist_ok=True)
final.save("assets/icon.png")
print("saved")
