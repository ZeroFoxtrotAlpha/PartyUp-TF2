"""Writes PartyUp's menu layouts. Everything uses the game's own controls and styles.

Change a page here, not in the .menu files, and run it from anywhere:

    python tools/pages.py

It writes PartyUp's six pages, and what PartyUp adds to the game's own pages.
"""
import os
MOD=os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),'package','mods','ZeroFoxtrotAlpha.PartyUp')
OUT=os.path.join(MOD,'mod','resource','ui','menus','')
KV=os.path.join(MOD,'keyvalues','resource','ui','menus','')
Q={'labelText','font_','rui','image','drawColor','fillColor','fgcolor_override','bgcolor_override','controlSettingsFile','ConVar','conCommand','destination','textAlignment','chatHistoryBgColor','chatEntryBgColor','chatEntryBgColorFocused'}
class Menu:
    def __init__(s,note): s.o=[]; s.note=note; s.names=set()
    def raw(s,t): s.o.append(t)
    def c(s,t): s.o.append(f'\t\t// {t}')
    def add(s,name,control,_style=None,_sub=None,_list=None,**k):
        assert name not in s.names,name; s.names.add(name)
        l=[f'\t\t{name}','\t\t{',f'\t\t\tControlName\t\t\t\t{control}']
        if _style: l.append(f"\t\t\tInheritProperties\t\t{_style}")
        for a,b in k.items():
            b=f'"{b}"' if a in Q or b=='' or ' ' in str(b) else b
            tabs='\t'*max(1,6-len(a)//4)
            l.append(f'\t\t\t{a}{tabs}{b}')
        if _list:
            l+=['\t\t\tlist','\t\t\t{']+[f'\t\t\t\t"{a}"\t{b}' for a,b in _list]+['\t\t\t}']
        if _sub: l+=_sub
        l.append('\t\t}'); s.o.append('\n'.join(l)); return name
    def pin(s,to,at='TOP_LEFT',to_at='BOTTOM_LEFT'): return dict(pin_to_sibling=to,pin_corner_to_sibling=at,pin_to_sibling_corner=to_at)
    def help(s,x,y,w,h):
        s.add('DescriptionBack','RuiPanel',xpos=x,ypos=y,wide=w,tall=h,visible=1,rui='ui/basic_border_box.rpak')
        s.add('Description','Label',xpos=x+24,ypos=y+16,wide=w-48,tall=h-32,visible=1,zpos=1,wrap=1,font='Default_27',labelText='',textAlignment='north-west',fgcolor_override='245 245 245 255')
    def write(s,file,title,shade=234):
        head=f'''resource/ui/menus/{file}
{{
	// {s.note}
	menu
	{{
		ControlName				Frame
		xpos					0
		ypos					0
		zpos					3
		wide					f0
		tall					f0
		autoResize				0
		visible					1
		enabled					1
		pinCorner				0
		PaintBackgroundType		0
		infocus_bgcolor_override	"0 0 0 0"
		outoffocus_bgcolor_override	"0 0 0 0"

		// Dark enough to read on any lobby, snow included.
		Shade
		{{
			ControlName				ImagePanel
			wide					%100
			tall					%100
			visible					1
			scaleImage				1
			image					"vgui/HUD/white"
			drawColor				"0 0 0 {shade}"
		}}

		Vignette
		{{
			ControlName				ImagePanel
			InheritProperties		MenuVignette
		}}
'''
        if title: head+=f'''
		Title
		{{
			ControlName				Label
			InheritProperties		MenuTitle
			labelText				"{title}"
		}}

		ImgTopBar
		{{
			ControlName				ImagePanel
			InheritProperties		MenuTopBar
		}}

		MatchmakingStatus
		{{
			ControlName				CNestedPanel
			xpos					0
			ypos					0
			wide					f0
			tall					f0
			visible					1
			controlSettingsFile		"resource/ui/menus/panels/matchmaking_status.res"
		}}
'''
        foot='''
		FooterButtons
		{
			ControlName				CNestedPanel
			InheritProperties		FooterButtons
		}
	}
}
'''
        os.makedirs(OUT,exist_ok=True)
        open(OUT+file,'w',encoding='utf-8',newline='\n').write(head+'\n'+'\n\n'.join(s.o)+'\n'+foot)

# ================================================================ Party page
m=Menu('PartyUp: the Party page. Actions on the left, the party as callsign cards on the right.')
n=13
for i in range(n):
    p=dict(xpos=96,ypos=160) if i==0 else m.pin(f'BtnAction{i-1}')
    m.add(f'BtnAction{i}','RuiButton','RuiSmallButton',scriptID=i,navUp=f'BtnAction{(i-1)%n}',navDown=f'BtnAction{(i+1)%n}',navRight='BtnSlot0',**({'tabPosition':1} if i==0 else {}),**p)
m.c("What the button you're on does.")
m.help(96,694,552,220)
m.add('LblParty','Label',xpos=680,ypos=160,wide=1136,tall=40,visible=1,font='DefaultBold_33',allcaps=1,labelText='',fgcolor_override='245 245 245 255')
W,H,G=272,146,16
for i in range(8):
    x=680+(i%4)*(W+G); y=208+(i//4)*(H+40+18)
    m.add(f'SlotBack{i}','RuiPanel',xpos=x,ypos=y,wide=W,tall=H+40,visible=1,rui='ui/basic_border_box.rpak')
    at=m.pin(f'SlotBack{i}','TOP_LEFT','TOP_LEFT')
    m.add(f'SlotCard{i}','RuiPanel',wide=W,tall=H,visible=0,zpos=1,scaleImage=1,rui='ui/callsign_basic.rpak',**at)
    m.add(f'SlotName{i}','Label',ypos=-50,wide=W,tall=40,visible=0,zpos=2,font='Default_27',textAlignment='center',labelText='',fgcolor_override='245 245 245 255',**at)
    m.add(f'SlotState{i}','Label',ypos=-H,wide=W,tall=40,visible=1,zpos=2,font='Default_27',textAlignment='center',labelText='',**at)
    m.add(f'SlotFocus{i}','ImagePanel',wide=W,tall=H+40,visible=0,zpos=3,scaleImage=1,image='vgui/white',drawColor='255 255 255 24',**at)
    m.add(f'BtnSlot{i}','BaseModHybridButton',wide=W,tall=H+40,visible=1,enabled=1,zpos=4,labelText='',scriptID=i,
          navLeft='BtnAction0' if i%4==0 else f'BtnSlot{i-1}',navRight=f'BtnSlot{min(i+1,7)}',navUp=f'BtnSlot{i-4 if i>3 else i}',navDown=f'BtnSlot{i+4 if i<4 else i}',**at)
m.add('InfoBack','RuiPanel',xpos=680,ypos=624,wide=1136,tall=290,visible=1,rui='ui/basic_border_box.rpak')
for i in range(6):
    m.add(f'LblInfo{i}','Label',xpos=704,ypos=638+i*44,wide=1088,tall=44,visible=1,zpos=1,font='Default_27',labelText='',textAlignment='west',fgcolor_override='245 245 245 255' if i==0 else '216 216 216 255')
m.write('partyup_hub.menu','Party')

# ================================================================ Settings
m=Menu("PartyUp: Party Settings, laid out like the game's Controls page.")
def head(name,text,x,y):
    m.add(f'Img{name}Header','ImagePanel','SubheaderBackground',xpos=x,ypos=y)
    m.add(f'Lbl{name}Header','Label','SubheaderText',labelText=text,**m.pin(f'Img{name}Header','LEFT','LEFT'))
OFFON=[('#SETTING_OFF',0),('#SETTING_ON',1)]
order=[]
def row(name,convar,lst,above,first=False,**k):
    m.add(name,'RuiButton','SwitchButton',style='DialogListButton',**({'xpos':-22} if first else {}),**m.pin(above),ConVar=convar,_list=lst,**k); order.append(name)
def nav(names):
    for i,nm in enumerate(names):
        t=[k for k,o in enumerate(m.o) if o.startswith(f'\t\t{nm}\n')][0]
        a,b=names[i-1],names[(i+1)%len(names)]
        m.o[t]=m.o[t].replace('\t\t\tpin_to_sibling\t',f'\t\t\tnavUp\t\t\t\t\t{a}\n\t\t\tnavDown\t\t\t\t\t{b}\n\t\t\tpin_to_sibling\t',1)
head('Follow','Following the Leader',96,160)
row('SwchFollow','party_follow',OFFON,'ImgFollowHeader',True,tabPosition=1)
row('SwchDelay','party_follow_delay',[('Right Away',0),('4 Seconds',4),('8 Seconds',8),('15 Seconds',15),('30 Seconds',30)],'SwchFollow')
row('SwchWait','party_wait',OFFON,'SwchDelay')
row('SwchAfk','party_afk',OFFON,'SwchWait')
head('Match','In a Match',96,390)
row('SwchHud','party_hud',OFFON,'ImgMatchHeader',True)
row('SwchMarkers','party_markers',OFFON,'SwchHud')
head('Chat','Party Chat',96,540)
row('SwchCompact','party_compact',OFFON,'ImgChatHeader',True)
row('SwchColorblind','party_colorblind',OFFON,'SwchCompact')
nav(order)
m.help(96,690,791,230)
order=[]
head('Controls','Controls',950,160)
m.add('BtnKeys','RuiButton','WideButton',xpos=-22,**m.pin('ImgControlsHeader')); order.append('BtnKeys')
head('Audio','Audio',950,270)
row('SwchSounds','party_sounds',OFFON,'ImgAudioHeader',True)
m.add('BtnVoice','RuiButton','WideButton',**m.pin('SwchSounds')); order.append('BtnVoice')
head('Privacy','Privacy',950,420)
row('SwchPrivate','party_private',OFFON,'ImgPrivacyHeader',True)
row('SwchDnd','party_dnd',[('#SETTING_OFF',0),('#SETTING_ON',1),('Favorites Only',2)],'SwchPrivate')
row('SwchStreamer','party_streamer',OFFON,'SwchDnd')
head('Sharing','Sharing',950,610)
row('SwchSong','party_song',OFFON,'ImgSharingHeader',True)
row('SwchDiscord','party_discord',[('#SETTING_OFF',0),("Next to Northstar's",1),('PartyUp Only',2)],'SwchSong')
nav(order)
head('Name','Party Name',950,760)
m.add('TxtName','TextEntry',xpos=972,ypos=812,wide=560,tall=40,zpos=3,visible=1,enabled=1,textHidden=0,editable=1,maxchars=24,font='Default_27',allowRightClickMenu=0,allowSpecialCharacters=1,unicode=1)
m.add('BtnName','RuiButton','RuiSmallButton',wide=170,xpos=10,**m.pin('TxtName','TOP_LEFT','TOP_RIGHT'))
m.write('partyup_settings.menu','Party Settings')

# ================================================================ Voice Chat
m=Menu("PartyUp: Voice Chat. Settings on the left, the devices to pick from on the right.")
order=[]
VALUE='245 245 245 255'
def listrow(tag,i,wide,labels,namewide,**k):
    b=f'Btn{tag}{i}'
    m.add(b,'BaseModHybridButton',wide=wide,tall=40,zpos=4,labelText='',scriptID=i,**k)
    at=m.pin(b,'TOP_LEFT','TOP_LEFT')
    m.add(f'Row{tag}{i}','RuiPanel',wide=wide,tall=40,zpos=1,visible=k['visible'],rui='ui/test_button.rpak',**at)
    m.add(f'Lbl{tag}Name{i}','Label',xpos=-12,wide=namewide,tall=40,zpos=2,visible=k['visible'],font='Default_27',labelText='',textAlignment='west',fgcolor_override='220 220 220 255',**at)
    for name,l in labels: m.add(f'Lbl{name}{i}','Label',tall=40,zpos=2,visible=0,font='Default_21',labelText='',**l)
def slider(name,convar,low,high,step,above,value,first=False):
    m.add(name,'SliderControl','SliderControl',conCommand=convar,minValue=low,maxValue=high,stepSize=step,inverseFill=0,_sub=["""			BtnDropButton
			{
				ControlName				RuiButton
				InheritProperties		WideButton
				clip 					0
				autoResize				1
				pinCorner				0
				visible					1
				enabled					1
				style					SliderButton
				command					""
			}"""],**({'xpos':-22} if first else {}),**m.pin(above)); order.append(name)
    m.add(value,'Label',xpos=8,wide=84,tall=40,visible=1,font='Default_27',labelText='',textAlignment='west',fgcolor_override=VALUE,**m.pin(name,'TOP_LEFT','TOP_RIGHT'))
head('Voice','Voice Chat',96,160)
row('SwchMode','party_voice',[('#SETTING_OFF',0),('Push to Talk',1),('Always On',2),('Muted',3)],'ImgVoiceHeader',True,tabPosition=1)
m.add('BtnKeys','RuiButton','WideButton',navRight='BtnMic0',**m.pin('SwchMode')); order.append('BtnKeys')
head('Gain','Your Microphone',96,310)
slider('SldGain','party_voice_gain','0.0','3.0','0.05','ImgGainHeader','LblGain',True)
slider('SldThreshold','party_voice_threshold','0.0','100.0','1.0','SldGain','LblThreshold')
m.c("The live level, right under the threshold's slider and on the same scale. The lighter part isn't loud enough to be sent.")
m.add('LblLevel','Label',xpos=-12,wide=420,tall=40,visible=1,font='Default_27',labelText='Microphone Level',textAlignment='west',fgcolor_override='216 216 216 255',**m.pin('SldThreshold'))
X,Y=118+438,310+45+80+11
for nm,w,h,z,c in (('MeterBack',293,18,0,'255 255 255 36'),('MeterGate',73,18,1,'255 255 255 44'),('MeterHeard',10,10,2,'90 220 110 255'),('MeterQuiet',10,10,2,'176 176 176 255')):
    m.add(nm,'ImagePanel',xpos=X,ypos=Y+(18-h)//2,wide=w,tall=h,zpos=z,visible=0 if z==2 else 1,scaleImage=1,image='vgui/HUD/white',drawColor=c)
m.add('BtnTest','RuiButton','WideButton',ypos=40,navRight='BtnMic0',**m.pin('SldThreshold')); order.append('BtnTest')
head('Volume','Your Party',96,540)
slider('SldVolume','party_voice_volume','0.0','2.0','0.05','ImgVolumeHeader','LblVolume',True)
nav(order)
m.help(96,650,791,240)
m.add('LblStatus','Label',xpos=96,ypos=898,wide=791,tall=70,visible=1,wrap=1,font='Default_27',labelText='',textAlignment='north-west',fgcolor_override='255 200 110 255')
R=8
def devices(tag,title,y,other,here):
    head(tag,title,950,y)
    for i in range(R):
        up=f'Btn{tag}{i-1}' if i else (f'Btn{other}{R-1}' if not here else f'Btn{tag}0'); down=f'Btn{tag}{i+1}' if i<R-1 else (f'Btn{other}0' if here else f'Btn{tag}{R-1}')
        listrow(tag,i,740,[(tag,dict(xpos=-16,wide=140,textAlignment='east',fgcolor_override='210 210 210 255',**m.pin(f'Btn{tag}{i}','RIGHT','RIGHT')))],570,
            visible=1 if i==0 else 0,navUp=up,navDown=down,navLeft='BtnKeys',**({'xpos':-22} if i==0 else {}),**m.pin(f'Img{tag}Header' if i==0 else f'Btn{tag}{i-1}'))
devices('Mic','Microphone',160,'Out',True)
devices('Out','Output',550,'Mic',False)
m.write('partyup_voice.menu','Voice Chat')

# ================================================================ Invite Friends
m=Menu('PartyUp: Invite Friends. Your Steam friends, whoever can play right now first.')
R=14
m.add('LblSearch','Label',xpos=118,ypos=160,wide=110,tall=40,visible=1,font='Default_27',labelText='Search',textAlignment='west',fgcolor_override='245 245 245 255')
m.add('TxtSearch','TextEntry',tabPosition=1,xpos=228,ypos=162,wide=420,tall=36,zpos=3,visible=1,enabled=1,textHidden=0,editable=1,font='Default_27',allowRightClickMenu=0,allowSpecialCharacters=0,unicode=1,navDown='BtnFriend0')
m.add('BtnShow','RuiButton','RuiSmallButton',wide=260,xpos=30,navDown='BtnFriend0',**m.pin('TxtSearch','TOP_LEFT','TOP_RIGHT'))
m.c('A row is the game\'s own row graphic, the texts on it, and a see-through button over them that takes the mouse.')
m.add('ListBack','RuiPanel',xpos=96,ypos=212,wide=864,tall=R*40+24,visible=1,rui='ui/basic_border_box.rpak')
for i in range(R):
    p=dict(xpos=108,ypos=224) if i==0 else m.pin(f'BtnFriend{i-1}')
    listrow('Friend',i,840,[('Friend',dict(xpos=-16,wide=400,textAlignment='east',fgcolor_override='210 210 210 255',**m.pin(f'BtnFriend{i}','RIGHT','RIGHT')))],480,
        visible=0,navUp=f'BtnFriend{i-1}' if i else 'BtnShow',navDown=f'BtnFriend{min(i+1,R-1)}',**p)
m.add('LblCount','Label',xpos=108,ypos=212+R*40+30,wide=840,tall=36,visible=1,font='Default_21',labelText='',textAlignment='west',fgcolor_override='210 210 210 255')
m.help(990,212,826,230)
m.write('partyup_invite.menu','Invite Friends')

# ================================================================ Servers
m=Menu('PartyUp: servers with room for the whole party.')
R=14
m.add('LblSearch','Label',xpos=118,ypos=160,wide=110,tall=40,visible=1,font='Default_27',labelText='Search',textAlignment='west',fgcolor_override='245 245 245 255')
m.add('TxtSearch','TextEntry',tabPosition=1,xpos=228,ypos=162,wide=380,tall=36,zpos=3,visible=1,enabled=1,textHidden=0,editable=1,font='Default_27',allowRightClickMenu=0,allowSpecialCharacters=1,unicode=1,navDown='BtnServer0')
m.add('BtnRoom','RuiButton','RuiSmallButton',wide=300,xpos=30,navDown='BtnServer0',navRight='BtnEmpty',**m.pin('TxtSearch','TOP_LEFT','TOP_RIGHT'))
m.add('BtnEmpty','RuiButton','RuiSmallButton',wide=300,xpos=10,navDown='BtnServer0',navLeft='BtnRoom',**m.pin('BtnRoom','TOP_LEFT','TOP_RIGHT'))
COL=[('Name','Server',118,560,'west'),('Players','Players',690,110,'center'),('Map','Map',810,220,'west'),('Mode','Mode',1040,220,'west')]
for k,t,x,w,a in COL:
    m.add(f'LblHead{k}','Label',xpos=x,ypos=208,wide=w,tall=34,visible=1,font='Default_21',allcaps=1,labelText=t,textAlignment=a,fgcolor_override='210 210 210 255')
m.c('A row is the game\'s own row graphic, the texts on it, and a see-through button over them that takes the mouse.')
m.add('ListBack','RuiPanel',xpos=96,ypos=242,wide=1184,tall=R*40+24,visible=1,rui='ui/basic_border_box.rpak')
for i in range(R):
    p=dict(xpos=108,ypos=254) if i==0 else m.pin(f'BtnServer{i-1}')
    listrow('Server',i,1160,[(k,dict(xpos=108-x,wide=w,textAlignment=a,fgcolor_override='220 220 220 255',**m.pin(f'BtnServer{i}','TOP_LEFT','TOP_LEFT'))) for k,t,x,w,a in COL[1:]],570,
        visible=0,navUp=f'BtnServer{i-1}' if i else 'BtnRoom',navDown=f'BtnServer{min(i+1,R-1)}',**p)
m.add('LblCount','Label',xpos=108,ypos=242+R*40+30,wide=1160,tall=36,visible=1,font='Default_21',labelText='',textAlignment='west',fgcolor_override='210 210 210 255')
m.c('The server you\'re on, the way the server browser shows it.')
m.add('DetailsBack','RuiPanel',xpos=1300,ypos=242,wide=516,tall=584,visible=1,rui='ui/basic_border_box.rpak')
m.add('MapImage','RuiPanel',xpos=1300,ypos=242,wide=516,tall=297,visible=0,scaleImage=1,zpos=1,rui='ui/basic_menu_image.rpak')
m.add('LblMap','Label',xpos=1316,ypos=486,wide=484,tall=50,visible=1,zpos=2,font='Default_43_DropShadow',allcaps=1,labelText='',textAlignment='east',fgcolor_override='255 255 255 255')
m.add('LblMode','Label',xpos=1316,ypos=452,wide=484,tall=36,visible=1,zpos=2,font='Default_28_DropShadow',allcaps=1,labelText='',textAlignment='east',fgcolor_override='255 255 255 255')
m.add('LblName','Label',xpos=1316,ypos=552,wide=484,tall=70,visible=1,zpos=2,wrap=1,font='Default_27',labelText='',textAlignment='north-west',fgcolor_override='245 245 245 255')
m.add('LblDetails','Label',xpos=1316,ypos=626,wide=484,tall=190,visible=1,zpos=2,wrap=1,font='Default_21',labelText='',textAlignment='north-west',fgcolor_override='210 210 210 255')
m.write('partyup_servers.menu','Servers')

# ================================================================ Quick chat wheel
m=Menu('PartyUp: quick chat. Eight lines in a ring (keys 1 to 8), and a box for your own.')
import math
m.add('TitleBack','RuiPanel',xpos='c-220',ypos=478,wide=440,tall=100,visible=1,rui='ui/basic_border_box.rpak')
m.add('LblTitle','Label',zpos=1,xpos='c-210',ypos=486,wide=420,tall=50,visible=1,font='DefaultBold_43',allcaps=1,labelText='Party Chat',textAlignment='center',fgcolor_override='245 245 245 255')
m.add('LblHint','Label',zpos=1,xpos='c-210',ypos=534,wide=420,tall=36,visible=1,font='Default_21',labelText='',textAlignment='center',fgcolor_override='230 230 230 255')
pos=[(0,-250),(330,-165),(430,-20),(330,125),(0,210),(-330,125),(-430,-20),(-330,-165)]
for i,(x,y) in enumerate(pos):
    cx=x-170; m.add(f'LineBack{i}','RuiPanel',xpos=f'c{cx-10:+d}',ypos=514+y,wide=360,tall=52,visible=1,rui='ui/basic_border_box.rpak'); m.add(f'BtnLine{i}','RuiButton','RuiSmallButton',wide=340,scriptID=i,**({'tabPosition':1} if i==0 else {}),xpos=f'c{cx:+d}',ypos=520+y,navRight=f'BtnLine{(i+1)%8}',navLeft=f'BtnLine{(i-1)%8}',navDown=f'BtnLine{(i+1)%8}',navUp=f'BtnLine{(i-1)%8}')
m.add('TxtBack','RuiPanel',xpos='c-460',ypos=826,wide=920,tall=64,visible=1,rui='ui/basic_border_box.rpak')
m.add('TxtMessage','TextEntry',xpos='c-448',ypos=838,wide=700,tall=40,zpos=3,visible=1,enabled=1,textHidden=0,editable=1,maxchars=200,font='Default_27',allowRightClickMenu=0,allowSpecialCharacters=1,unicode=1)
m.add('BtnSend','RuiButton','RuiSmallButton',wide=180,xpos=10,**m.pin('TxtMessage','TOP_LEFT','TOP_RIGHT'))
m.write('partyup_wheel.menu','',190)

# ================================================================ additions to the game's own layouts
def patch(rel,body,wrap):
    os.makedirs(os.path.dirname(KV+rel) or KV,exist_ok=True)
    root=f'resource/ui/menus/{rel}'
    if wrap: body='\tmenu\n\t{\n'+body+'\n\t}'
    open(KV+rel,'w',encoding='utf-8',newline='\n').write(f'{root}\n{{\n{body}\n}}\n')
def block(m): return '\n\n'.join(m.o)
m=Menu('')
m.c("PartyUp: the party, where the network's members used to be. The first entry is only a corner to hang the rest on.")
m.add('PartyUpAnchor','Label',xpos='%5',ypos=0,wide=1,tall=1,visible=1,labelText='')
for nm,y in (('PartyUpHint',-62),('PartyUpHintAlone',-110)): m.add(nm,'Label',xpos=-24,ypos=y,wide=1100,tall=40,zpos=1001,visible=1,font='Default_27',labelText='',textAlignment='west',fgcolor_override='240 240 240 190',**m.pin('PartyUpAnchor','TOP_LEFT','TOP_LEFT'))
for i in range(8):
    m.add(f'PartyUpMember{i}','Label',xpos=-(24+(i%3)*380),ypos=-(62+(i//3)*48),wide=370,tall=44,zpos=1001,visible=1,font='Default_27',labelText='',textAlignment='west',fgcolor_override='240 240 240 210',**m.pin('PartyUpAnchor','TOP_LEFT','TOP_LEFT'))
patch('panels/chatroom.res',block(m).replace('\n\t\t','\n\t')[1:],False)
AUDIO='''

		// PartyUp: which speakers the game plays on, above the speaker setup it goes with.

		SwchPartyUpOutput
		{
			ControlName				RuiButton
			InheritProperties		SwitchButton
			style					DialogListButton
			xpos					120
			ypos					600
			navUp					SwchSoundClassicMusic
			navDown					SldMasterVolume
		}
		SwchSpeakerConfig
		{
			ypos					80
		}
		SwchSoundClassicMusic
		{
			navDown					SwchPartyUpOutput
		}
		SldMasterVolume
		{
			navUp					SwchPartyUpOutput
		}'''
def screen(rel,*box,z=-1,more=''):
    m=Menu(''); m.c('PartyUp: dark enough to read on any lobby, snow included.')
    m.add('PartyUpShade','ImagePanel',wide='%100',tall='%100',zpos=z,visible=1,scaleImage=1,image='vgui/HUD/white',drawColor='0 0 0 234')
    if box:
        x,y,w,h=box
        m.c("The match lobby's chat, on this screen too.")
        m.add('PartyUpChat','CBaseHudChat','ChatBox',xpos=x,ypos=y,wide=w,tall=h,zpos=5,visible=1,enabled=1,destination='match',messageModeAlwaysOn=1)
    patch(rel,block(m)+more,True)
screen('map_select.menu',1500,470,330,470)
screen('mode_select.menu',740,846,860,110)
screen('custom_match_settings.menu',96,828,1000,140)
screen('custom_match_settings_categories.menu',96,828,1000,140)
screen('private_lobby.menu')
screen('mousekeyboardbindings.menu')
# The game's settings, and what Northstar adds to the menus. Theirs have panels of their own at -1.
for rel in ('video','audio_video','controls','controls_advanced_look','gamepadlayout','advanced_hud','server_browser','connect_password','mod_settings','modlist'):
    screen(rel+'.menu',z=-2)
screen('audio.menu',z=-2,more=AUDIO)
print('Wrote the pages.')
