"""Writes PartyUp's menu layouts. Everything uses the game's own controls and styles.

Change a page here, not in the .menu files, and run it from anywhere:

    python tools/pages.py

It writes PartyUp's six pages in two sizes, and what PartyUp adds to the game's own pages. The large
ones are for touch and for a TV: the names of what's on a page are the same in both, so the scripts are too.

Sizes are for a screen that's 1080 high. A 16:9 screen is 1920 wide then, but the Steam Deck's is only
1728: everything ends at RIGHT, so no screen cuts anything off.
"""
import os
MOD=os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),'package','mods','ZeroFoxtrotAlpha.PartyUp')
OUT=os.path.join(MOD,'mod','resource','ui','menus','')
KV=os.path.join(MOD,'keyvalues','resource','ui','menus','')
Q={'labelText','font_','rui','image','drawColor','fillColor','fgcolor_override','bgcolor_override','controlSettingsFile','ConVar','conCommand','destination','textAlignment','chatHistoryBgColor','chatEntryBgColor','chatEntryBgColorFocused'}
RIGHT=1680
# The Large Layout. A finger needs 7 mm, which is 59 pixels on the Deck's screen and 80 of these.
BIG=84
FOOT=962
# A text box's own background is see-through black, which is nothing at all on a dark page.
BOX='255 255 255 34'
GLOW='255 255 255 56' # over what you select, when the game's own buttons don't show it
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
    def box(s,name,**k):
        """A text box you can see on a dark page."""
        s.add(name,'TextEntry',visible=1,enabled=1,zpos=3,textHidden=0,editable=1,font='Default_27',bgcolor_override=BOX,allowRightClickMenu=0,unicode=1,**k)
    def nav(s,name,**to):
        """Where the D-pad and the arrow keys go from here, for a control that's on the page already."""
        i=next(i for i,o in enumerate(s.o) if o.startswith(f'\t\t{name}\n'))
        for a in to: assert f'\t{a}\t' not in s.o[i],(name,a)
        s.o[i]=s.o[i].replace('\n\t\t{\n','\n\t\t{\n'+''.join(f'\t\t\tnav{a}\t\t\t\t\t{b}\n' for a,b in to.items()),1)
    def ring(s,names):
        """Down goes to the next one, and from the last one back to the first. Hidden ones are passed over."""
        for i,n in enumerate(names): s.nav(n,Up=names[i-1],Down=names[(i+1)%len(names)])
    def ends(s,tag,above,**at):
        """Two spots nobody sees, above a list's first row and under its last. Getting to one scrolls the list (partyup_rows.nut)."""
        for end in ('Top','Bottom'):
            s.add(f'{tag}{end}','RuiButton',wide=0,tall=0,visible=1,enabled=1,labelText='',navUp=above,navDown=above,**at)
    def help(s,x,y,w,h):
        s.add('DescriptionBack','RuiPanel',xpos=x,ypos=y,wide=w,tall=h,visible=1,rui='ui/basic_border_box.rpak')
        s.add('Description','Label',xpos=x+24,ypos=y+16,wide=w-48,tall=h-32,visible=1,zpos=1,wrap=1,font='Default_27',labelText='',textAlignment='north-west',fgcolor_override='245 245 245 255')
    def group(s,i,names):
        """What the Settings page shows and hides together."""
        for n in names:
            at=next(k for k,o in enumerate(s.o) if o.startswith(f'\t\t{n}\n'))
            s.o[at]=s.o[at].replace('\n\t\t{\n',f'\n\t\t{{\n\t\t\tclassname\t\t\t\t\tPartyUpGroup{i}\n',1)
    def write(s,file,title,shade=234,large=False):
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
        where='InheritProperties		FooterButtons' if not large else '''xpos					0
			ypos					FOOT
			wide					%100
			tall					BIG
			zpos					5
			visible					1
			controlSettingsFile		"resource/ui/menus/panels/partyup_footer_large.res"'''.replace('FOOT',str(FOOT)).replace('BIG',str(BIG))
        foot=f'''
		FooterButtons
		{{
			ControlName				CNestedPanel
			{where}
		}}
	}}
}}
'''
        os.makedirs(OUT,exist_ok=True)
        open(OUT+file,'w',encoding='utf-8',newline='\n').write(head+'\n'+'\n\n'.join(s.o)+'\n'+foot)

# ================================================================ Party page
m=Menu('PartyUp: the Party page. Actions on the left, the party as callsign cards on the right.')
n=13
for i in range(n):
    p=dict(xpos=96,ypos=160) if i==0 else m.pin(f'BtnAction{i-1}')
    m.add(f'BtnAction{i}','RuiButton','RuiSmallButton',scriptID=i,navUp=f'BtnAction{(i-1)%n}',navDown=f'BtnAction{(i+1)%n}',navRight='BtnSlot0',**({'tabPosition':1} if i==0 else {}),**p)
m.c("Over an action that has to wait. The game's own locked look is black on black here.")
for i in range(n): m.add(f'DimAction{i}','ImagePanel',wide=538,tall=40,zpos=3,visible=0,scaleImage=1,image='vgui/HUD/white',drawColor='0 0 0 120',**m.pin(f'BtnAction{i}','TOP_LEFT','TOP_LEFT'))
m.c("What the button you're on does.")
m.help(96,694,552,220)
X,WIDE=680,RIGHT-680
m.add('LblParty','Label',xpos=X,ypos=160,wide=WIDE,tall=40,visible=1,font='DefaultBold_33',allcaps=1,labelText='',fgcolor_override='245 245 245 255')
W,H,G=238,128,16
for i in range(8):
    x=X+(i%4)*(W+G); y=208+(i//4)*(H+40+G)
    m.add(f'SlotBack{i}','RuiPanel',xpos=x,ypos=y,wide=W,tall=H+40,visible=1,rui='ui/basic_border_box.rpak')
    at=m.pin(f'SlotBack{i}','TOP_LEFT','TOP_LEFT')
    m.add(f'SlotCard{i}','RuiPanel',wide=W,tall=H,visible=0,zpos=1,scaleImage=1,rui='ui/callsign_basic.rpak',**at)
    m.add(f'SlotName{i}','Label',ypos=-50,wide=W,tall=40,visible=0,zpos=2,font='Default_27',textAlignment='center',labelText='',fgcolor_override='245 245 245 255',**at)
    m.add(f'SlotState{i}','Label',ypos=-H,wide=W,tall=40,visible=1,zpos=2,font='Default_27',textAlignment='center',labelText='',**at)
    m.add(f'SlotFocus{i}','ImagePanel',wide=W,tall=H+40,visible=0,zpos=3,scaleImage=1,image='vgui/white',drawColor=GLOW,**at)
    m.add(f'BtnSlot{i}','BaseModHybridButton',wide=W,tall=H+40,visible=1,enabled=1,zpos=4,labelText='',scriptID=i,
          navLeft='BtnAction0' if i%4==0 else f'BtnSlot{i-1}',navRight=f'BtnSlot{min(i+1,7)}',navUp=f'BtnSlot{i-4 if i>3 else i}',navDown=f'BtnSlot{i+4 if i<4 else i}',**at)
Y=208+2*(H+40+G)
m.add('InfoBack','RuiPanel',xpos=X,ypos=Y,wide=WIDE,tall=914-Y,visible=1,rui='ui/basic_border_box.rpak')
for i in range(6):
    m.add(f'LblInfo{i}','Label',xpos=X+24,ypos=Y+20+i*49,wide=WIDE-48,tall=49,visible=1,zpos=1,font='Default_27',labelText='',textAlignment='west',fgcolor_override='245 245 245 255' if i==0 else '216 216 216 255')
m.write('partyup_hub.menu','#PU_PARTY')

# ================================================================ Settings
m=Menu("PartyUp: Party Settings, laid out like the game's Controls page.")
def head(name,text,x,y):
    m.add(f'Img{name}Header','ImagePanel','SubheaderBackground',xpos=x,ypos=y)
    m.add(f'Lbl{name}Header','Label','SubheaderText',labelText=text,**m.pin(f'Img{name}Header','LEFT','LEFT'))
OFFON=[('#SETTING_OFF',0),('#SETTING_ON',1)]
order=[]
def row(name,convar,lst,above,first=False,**k):
    m.add(name,'RuiButton','SwitchButton',style='DialogListButton',**({'xpos':-22} if first else {}),**m.pin(above),ConVar=convar,_list=lst,**k); order.append(name)
head('Follow','#PU_SETTINGS_FOLLOWING_THE_LEADER',96,160)
row('SwchFollow','party_follow',OFFON,'ImgFollowHeader',True,tabPosition=1)
row('SwchDelay','party_follow_delay',[('#PU_PAGE_RIGHT_AWAY',0),('#PU_PAGE_4_SECONDS',4),('#PU_PAGE_8_SECONDS',8),('#PU_PAGE_15_SECONDS',15),('#PU_PAGE_30_SECONDS',30)],'SwchFollow')
row('SwchWait','party_wait',OFFON,'SwchDelay')
row('SwchAfk','party_afk',OFFON,'SwchWait')
head('Match','#PU_SETTINGS_IN_A_MATCH',96,390)
row('SwchHud','party_hud',OFFON,'ImgMatchHeader',True)
row('SwchMarkers','party_markers',OFFON,'SwchHud')
m.add('BtnSplit','RuiButton','WideButton',navLeft='BtnSplit',navRight='BtnVoice',**m.pin('SwchMarkers')); order.append('BtnSplit')
head('Chat','#PU_PAGE_PARTY_CHAT',96,576)
row('SwchCompact','party_compact',OFFON,'ImgChatHeader',True)
row('SwchColorblind','party_colorblind',OFFON,'SwchCompact')
m.help(96,722,791,206)
head('Controls','#PU_SETTINGS_CONTROLS',950,160)
m.add('BtnKeys','RuiButton','WideButton',xpos=-22,navLeft='SwchFollow',**m.pin('ImgControlsHeader')); order.append('BtnKeys')
row('SwchDpad','party_dpad',OFFON,'BtnKeys')
row('SwchLarge','party_large',[('#PU_PAGE_AUTO',0),('#SETTING_ON',1),('#SETTING_OFF',2)],'SwchDpad')
head('Audio','#PU_PAGE_AUDIO',950,336)
row('SwchSounds','party_sounds',OFFON,'ImgAudioHeader',True)
m.add('BtnVoice','RuiButton','WideButton',navLeft='SwchHud',**m.pin('SwchSounds')); order.append('BtnVoice')
head('Privacy','#PU_SETTINGS_PRIVACY',950,472)
row('SwchPrivate','party_private',OFFON,'ImgPrivacyHeader',True)
row('SwchDnd','party_dnd',[('#SETTING_OFF',0),('#SETTING_ON',1),('#PU_COMMANDS_FAVORITES_ONLY',2)],'SwchPrivate')
row('SwchStreamer','party_streamer',OFFON,'SwchDnd')
head('Sharing','#PU_SETTINGS_SHARING',950,648)
row('SwchDiscord','party_discord',[('#SETTING_OFF',0),("#PU_PAGE_NEXT_TO_NORTHSTARS",1),('#PU_PAGE_PARTYUP_ONLY',2)],'ImgSharingHeader',True)
row('SwchSong','party_song',OFFON,'SwchDiscord')
head('Name','#PU_SETTINGS_PARTY_NAME',950,784)
m.box('TxtName',xpos=972,ypos=836,wide=530,tall=40,maxchars=24,allowSpecialCharacters=1,navRight='BtnName')
m.add('BtnName','RuiButton','RuiSmallButton',wide=170,xpos=8,navLeft='TxtName',**m.pin('TxtName','TOP_LEFT','TOP_RIGHT'))
m.add('LblManager','Label',xpos=972,ypos=888,wide=RIGHT-972,tall=64,visible=1,wrap=1,font='Default_27',labelText='',textAlignment='north-west',fgcolor_override='210 210 210 255')
# One way through everything: the switches use left and right themselves.
m.ring(order+['TxtName','BtnName'])
m.group(0,['SwchSong','SwchDiscord','ImgNameHeader','LblNameHeader','TxtName','BtnName'])
m.write('partyup_settings.menu','#PU_HUB_PARTY_SETTINGS')

# ================================================================ Split Screen
LAYOUTS=[('#PU_SPLIT_AUTOMATIC',0),('#PU_SPLIT_TOP_AND_BOTTOM',1),('#PU_SPLIT_SIDE_BY_SIDE',2)]
m=Menu('PartyUp: Split Screen. The settings on the left, and how it works on the right.')
order=[]
head('Split','#PU_SPLIT_SPLIT_SCREEN',96,160)
row('SwchSplit','party_split',OFFON,'ImgSplitHeader',True,tabPosition=1)
row('SwchLayout','party_split_layout',LAYOUTS,'SwchSplit')
row('SwchShare','party_split_share',OFFON,'SwchLayout')
head('Names','#PU_SPLIT_NAMES',96,370)
for i in (2,3,4):
    y=422+(i-2)*52
    m.add(f'LblName{i}','Label',xpos=118,ypos=y,wide=200,tall=40,visible=1,font='Default_27',labelText='',textAlignment='west',fgcolor_override='216 216 216 255')
    m.box(f'TxtName{i}',xpos=330,ypos=y,wide=530,tall=40,maxchars=24,allowSpecialCharacters=1); order.append(f'TxtName{i}')
m.add('BtnForget','RuiButton','WideButton',xpos=-22,ypos=12,**m.pin('LblName4')); order.append('BtnForget')
m.help(96,640,791,190)
m.add('HowBack','RuiPanel',xpos=950,ypos=160,wide=RIGHT-950,tall=670,visible=1,rui='ui/basic_border_box.rpak')
m.add('LblHow','Label',xpos=974,ypos=180,wide=RIGHT-950-48,tall=630,visible=1,zpos=1,wrap=1,font='Default_27',labelText='',textAlignment='north-west',fgcolor_override='245 245 245 255')
m.ring(order)
m.write('partyup_split.menu','#PU_SPLIT_SPLIT_SCREEN')

m=Menu("PartyUp: where a hidden copy waits until it's in the match. Nobody ever sees it.")
m.write('partyup_seat.menu','')

# ---------------- another player's page
PAD=[('Aim','aim',[('#SETTING_SENSITIVITY_VERYLOW',0),('#SETTING_SENSITIVITY_LOW',1),('#SETTING_SENSITIVITY_DEFAULT',2),('#SETTING_SENSITIVITY_HIGH',3),('#SETTING_SENSITIVITY_VERY_HIGH',4),('#SETTING_SENSITIVITY_SUPER_HIGH',5),('#SETTING_SENSITIVITY_ULTRA_HIGH',6),('#SETTING_SENSITIVITY_INSANE',7)]),
     ('Ads','ads',[('#SETTING_SENSITIVITY_SAME',-1),('#SETTING_SENSITIVITY_VERYLOW',0),('#SETTING_SENSITIVITY_LOW',1),('#SETTING_SENSITIVITY_DEFAULT_NUM',2),('#SETTING_SENSITIVITY_HIGH',3),('#SETTING_SENSITIVITY_VERY_HIGH',4),('#SETTING_SENSITIVITY_SUPER_HIGH',5),('#SETTING_SENSITIVITY_ULTRA_HIGH',6),('#SETTING_SENSITIVITY_INSANE',7)]),
     ('Curve','curve',[(f'#LOOKSTICK_AIMING_{i}',i) for i in range(5)]),
     ('Invert','invert',[('#SETTING_OFF',0),('#SETTING_INVERTED',1)]),
     ('Rumble','rumble',OFFON),
     ('Buttons','buttons',[('#SETTING_DEFAULT',0),('#BUMPER_JUMPER',1),('#BUMPER_JUMPER_ALT',2),('#POGO_STICK',3),('#GAMEPAD_NINJA',6),('#BUTTON_KICKER',4),('#CIRCLE',5)]),
     ('South','south',[('#NO',0),('#YES',1)]),
     ('Sticks','sticks',[('#SETTING_DEFAULT',0),('#SOUTHPAW',1),('#LEGACY',2),('#LEGACY_SOUTHPAW',3)])]
m=Menu("PartyUp: the page of somebody else who plays on this screen. What's theirs on the left, their controller on the right.")
order=[]
def wide(name,above,**k):
    m.add(name,'RuiButton','WideButton',navRight='SwchAim',**m.pin(above),**k); order.append(name)
head('Loadouts','#PU_COUCH_LOADOUTS',96,160)
wide('BtnPilot','ImgLoadoutsHeader',xpos=-22,tabPosition=1)
wide('BtnTitan','BtnPilot')
head('Here','#PU_COUCH_HERE',96,330)
wide('BtnTeam','ImgHereHeader',xpos=-22)
wide('BtnLeave','BtnTeam')
m.help(96,500,791,230)
head('Pad','#PU_COUCH_PAD',950,160)
for i,(name,convar,lst) in enumerate(PAD): row('Swch'+name,'party_couch_'+convar,lst,'Swch'+PAD[i-1][0] if i else 'ImgPadHeader',not i)
m.ring(order)
m.write('partyup_couch.menu',' ') # the script writes their name there

# ================================================================ Voice Chat
m=Menu("PartyUp: Voice Chat. Settings on the left, the devices to pick from on the right.")
order=[]
VALUE='245 245 245 255'
def listrow(tag,i,wide,labels,namewide,tall=40,fonts=('Default_27','Default_21'),**k):
    b=f'Btn{tag}{i}'
    m.add(b,'BaseModHybridButton',wide=wide,tall=tall,zpos=4,labelText='',scriptID=i,**k)
    at=m.pin(b,'TOP_LEFT','TOP_LEFT')
    m.add(f'Row{tag}{i}','RuiPanel',wide=wide,tall=tall,zpos=1,visible=k['visible'],rui='ui/test_button.rpak',**at)
    m.add(f'Lbl{tag}Name{i}','Label',xpos=-12,wide=namewide,tall=tall,zpos=2,visible=k['visible'],font=fonts[0],labelText='',textAlignment='west',fgcolor_override='220 220 220 255',**at)
    for name,l in labels: m.add(f'Lbl{name}{i}','Label',tall=tall,zpos=2,visible=0,font=fonts[1],labelText='',**l)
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
head('Voice','#PU_SETTINGS_VOICE_CHAT',96,160)
row('SwchMode','party_voice',[('#SETTING_OFF',0),('#PU_PUSH_TO_TALK',1),('#PU_VOICE_ALWAYS_ON',2),('#PU_VOICE_MUTED',3)],'ImgVoiceHeader',True,tabPosition=1)
m.add('BtnKeys','RuiButton','WideButton',navLeft='BtnKeys',navRight='BtnMic0',**m.pin('SwchMode')); order.append('BtnKeys')
head('Gain','#PU_PAGE_YOUR_MICROPHONE',96,310)
slider('SldGain','party_voice_gain','0.0','3.0','0.05','ImgGainHeader','LblGain',True)
slider('SldThreshold','party_voice_threshold','0.0','100.0','1.0','SldGain','LblThreshold')
m.c("The live level, right under the threshold's slider and on the same scale. The lighter part isn't loud enough to be sent.")
m.add('LblLevel','Label',xpos=-12,wide=420,tall=40,visible=1,font='Default_27',labelText='#PU_PAGE_MICROPHONE_LEVEL',textAlignment='west',fgcolor_override='216 216 216 255',**m.pin('SldThreshold'))
X,Y=118+438,310+45+80+11
for nm,w,h,z,c in (('MeterBack',293,18,0,'255 255 255 36'),('MeterGate',73,18,1,'255 255 255 44'),('MeterHeard',10,10,2,'90 220 110 255'),('MeterQuiet',10,10,2,'176 176 176 255')):
    m.add(nm,'ImagePanel',xpos=X,ypos=Y+(18-h)//2,wide=w,tall=h,zpos=z,visible=0 if z==2 else 1,scaleImage=1,image='vgui/HUD/white',drawColor=c)
m.add('BtnTest','RuiButton','WideButton',ypos=40,navLeft='BtnTest',navRight='BtnOut0',**m.pin('SldThreshold')); order.append('BtnTest')
head('Volume','#PU_HUB_YOUR_PARTY',96,540)
slider('SldVolume','party_voice_volume','0.0','2.0','0.05','ImgVolumeHeader','LblVolume',True)
m.help(96,650,791,240)
m.add('LblStatus','Label',xpos=96,ypos=898,wide=791,tall=70,visible=1,wrap=1,font='Default_27',labelText='',textAlignment='north-west',fgcolor_override='255 200 110 255')
R=8
def devices(tag,title,y,back):
    head(tag,title,950,y)
    for i in range(R):
        listrow(tag,i,740,[(tag,dict(xpos=-16,wide=140,textAlignment='east',fgcolor_override='210 210 210 255',**m.pin(f'Btn{tag}{i}','RIGHT','RIGHT')))],570,
            visible=1 if i==0 else 0,navLeft=back,**({'xpos':-22} if i==0 else {}),**m.pin(f'Img{tag}Header' if i==0 else f'Btn{tag}{i-1}'))
        order.append(f'Btn{tag}{i}')
devices('Mic','#PU_PAGE_MICROPHONE',160,'BtnKeys')
devices('Out','#PU_PAGE_OUTPUT',550,'BtnTest')
m.ring(order)
m.write('partyup_voice.menu','#PU_SETTINGS_VOICE_CHAT')

# ================================================================ Invite Friends
m=Menu('PartyUp: Invite Friends. Your Steam friends, whoever can play right now first.')
R=14
m.add('LblSearch','Label',xpos=118,ypos=160,wide=110,tall=40,visible=1,font='Default_27',labelText='#PU_PAGE_SEARCH',textAlignment='west',fgcolor_override='245 245 245 255')
m.box('TxtSearch',tabPosition=1,xpos=228,ypos=162,wide=420,tall=36,allowSpecialCharacters=0,navRight='BtnShow',navDown='BtnFriend0')
m.add('BtnShow','RuiButton','RuiSmallButton',wide=260,xpos=30,navLeft='TxtSearch',navDown='BtnFriend0',**m.pin('TxtSearch','TOP_LEFT','TOP_RIGHT'))
m.ends('Friends','BtnShow',xpos=108,ypos=224)
m.c('A row is the game\'s own row graphic, the texts on it, and a see-through button over them that takes the mouse.')
m.add('ListBack','RuiPanel',xpos=96,ypos=212,wide=864,tall=R*40+24,visible=1,rui='ui/basic_border_box.rpak')
for i in range(R):
    p=dict(xpos=108,ypos=224) if i==0 else m.pin(f'BtnFriend{i-1}')
    listrow('Friend',i,840,[('Friend',dict(xpos=-16,wide=400,textAlignment='east',fgcolor_override='210 210 210 255',**m.pin(f'BtnFriend{i}','RIGHT','RIGHT')))],480,
        visible=0,navUp=f'BtnFriend{i-1}' if i else 'FriendsTop',navDown=f'BtnFriend{i+1}' if i<R-1 else 'FriendsBottom',**p)
m.add('LblCount','Label',xpos=108,ypos=212+R*40+30,wide=840,tall=36,visible=1,font='Default_21',labelText='',textAlignment='west',fgcolor_override='210 210 210 255')
m.help(990,212,RIGHT-990,230)
m.write('partyup_invite.menu','#PU_INVITE_FRIENDS')

# ================================================================ Servers
m=Menu('PartyUp: servers with room for the whole party.')
R=14
m.add('LblSearch','Label',xpos=118,ypos=160,wide=110,tall=40,visible=1,font='Default_27',labelText='#PU_PAGE_SEARCH',textAlignment='west',fgcolor_override='245 245 245 255')
m.box('TxtSearch',tabPosition=1,xpos=228,ypos=162,wide=380,tall=36,allowSpecialCharacters=1,navRight='BtnRoom',navDown='BtnServer0')
m.add('BtnRoom','RuiButton','RuiSmallButton',wide=300,xpos=30,navDown='BtnServer0',navLeft='TxtSearch',navRight='BtnEmpty',**m.pin('TxtSearch','TOP_LEFT','TOP_RIGHT'))
m.add('BtnEmpty','RuiButton','RuiSmallButton',wide=300,xpos=10,navDown='BtnServer0',navLeft='BtnRoom',**m.pin('BtnRoom','TOP_LEFT','TOP_RIGHT'))
COL=[('Name','#PU_PAGE_SERVER',118,500,'west'),('Players','#PU_PAGE_PLAYERS',628,96,'center'),('Map','#PU_PAGE_MAP',736,204,'west'),('Mode','#PU_PAGE_MODE',948,208,'west')]
m.ends('Servers','BtnRoom',xpos=108,ypos=254)
for k,t,x,w,a in COL:
    m.add(f'LblHead{k}','Label',xpos=x,ypos=208,wide=w,tall=34,visible=1,font='Default_21',allcaps=1,labelText=t,textAlignment=a,fgcolor_override='210 210 210 255')
m.c('A row is the game\'s own row graphic, the texts on it, and a see-through button over them that takes the mouse.')
m.add('ListBack','RuiPanel',xpos=96,ypos=242,wide=1072,tall=R*40+24,visible=1,rui='ui/basic_border_box.rpak')
for i in range(R):
    p=dict(xpos=108,ypos=254) if i==0 else m.pin(f'BtnServer{i-1}')
    listrow('Server',i,1048,[(k,dict(xpos=108-x,wide=w,textAlignment=a,fgcolor_override='220 220 220 255',**m.pin(f'BtnServer{i}','TOP_LEFT','TOP_LEFT'))) for k,t,x,w,a in COL[1:]],500,
        visible=0,navUp=f'BtnServer{i-1}' if i else 'ServersTop',navDown=f'BtnServer{i+1}' if i<R-1 else 'ServersBottom',**p)
m.add('LblCount','Label',xpos=108,ypos=242+R*40+30,wide=1048,tall=36,visible=1,font='Default_21',labelText='',textAlignment='west',fgcolor_override='210 210 210 255')
m.c('The server you\'re on, the way the server browser shows it.')
X=1188; W=RIGHT-X; H=W*297//516
m.add('DetailsBack','RuiPanel',xpos=X,ypos=242,wide=W,tall=584,visible=1,rui='ui/basic_border_box.rpak')
m.add('MapImage','RuiPanel',xpos=X,ypos=242,wide=W,tall=H,visible=0,scaleImage=1,zpos=1,rui='ui/basic_menu_image.rpak')
m.add('LblMap','Label',xpos=X+16,ypos=242+H-53,wide=W-32,tall=50,visible=1,zpos=2,font='Default_43_DropShadow',allcaps=1,labelText='',textAlignment='east',fgcolor_override='255 255 255 255')
m.add('LblMode','Label',xpos=X+16,ypos=242+H-87,wide=W-32,tall=36,visible=1,zpos=2,font='Default_28_DropShadow',allcaps=1,labelText='',textAlignment='east',fgcolor_override='255 255 255 255')
m.add('LblName','Label',xpos=X+16,ypos=242+H+13,wide=W-32,tall=70,visible=1,zpos=2,wrap=1,font='Default_27',labelText='',textAlignment='north-west',fgcolor_override='245 245 245 255')
m.add('LblDetails','Label',xpos=X+16,ypos=242+H+87,wide=W-32,tall=204,visible=1,zpos=2,wrap=1,font='Default_21',labelText='',textAlignment='north-west',fgcolor_override='210 210 210 255')
m.write('partyup_servers.menu','#PU_SERVERS_SERVERS')

# ================================================================ Quick chat wheel
m=Menu('PartyUp: quick chat. Eight lines in a ring (keys 1 to 8), and a box for your own.')
import math
m.add('TitleBack','RuiPanel',xpos='c-220',ypos=478,wide=440,tall=100,visible=1,rui='ui/basic_border_box.rpak')
m.add('LblTitle','Label',zpos=1,xpos='c-210',ypos=486,wide=420,tall=50,visible=1,font='DefaultBold_43',allcaps=1,labelText='#PU_PAGE_PARTY_CHAT',textAlignment='center',fgcolor_override='245 245 245 255')
m.add('LblHint','Label',zpos=1,xpos='c-210',ypos=534,wide=420,tall=36,visible=1,font='Default_21',labelText='',textAlignment='center',fgcolor_override='230 230 230 255')
pos=[(0,-250),(330,-165),(430,-20),(330,125),(0,210),(-330,125),(-430,-20),(-330,-165)]
for i,(x,y) in enumerate(pos):
    cx=x-170; m.add(f'LineBack{i}','RuiPanel',xpos=f'c{cx-10:+d}',ypos=514+y,wide=360,tall=52,visible=1,rui='ui/basic_border_box.rpak')
    # The way each line lies from the one you're on. The last one leads on to the box under the ring.
    near=lambda *to: f'BtnLine{(i+to[0])%8}' if to else f'BtnLine{i}'
    way=dict(navUp=near() if i==0 else near(-1 if i<5 else 1),navDown='TxtMessage' if i==4 else near(1 if i<4 else -1),navRight=near() if i in (1,2,3) else near(1 if i in (0,7,6) else -1),navLeft=near() if i in (5,6,7) else near(-1 if i in (0,1,2) else 1))
    m.add(f'BtnLine{i}','RuiButton','RuiSmallButton',wide=340,scriptID=i,**({'tabPosition':1} if i==0 else {}),xpos=f'c{cx:+d}',ypos=520+y,**way)
m.add('TxtBack','RuiPanel',xpos='c-460',ypos=826,wide=920,tall=64,visible=1,rui='ui/basic_border_box.rpak')
m.c('Nothing is picked while the right stick is in the middle.')
m.add('BtnMiddle','RuiButton',xpos='c0',ypos=540,wide=0,tall=0,visible=1,enabled=1,labelText='')
m.box('TxtMessage',xpos='c-448',ypos=838,wide=700,tall=40,maxchars=200,allowSpecialCharacters=1,navUp='BtnLine4',navRight='BtnSend')
m.add('BtnSend','RuiButton','RuiSmallButton',wide=180,xpos=10,navUp='BtnLine4',navLeft='TxtMessage',**m.pin('TxtMessage','TOP_LEFT','TOP_RIGHT'))
m.write('partyup_wheel.menu','',205)

# ================================================================ the Large Layout
BIGFONT='Default_31'
FONTS=(BIGFONT,'Default_27')
VALX,VALWIDE=37,279 # between the arrows that BLANK leaves room for
def plate(name,x,y,w,h,z=0): m.add(name,'RuiPanel',xpos=x,ypos=y,wide=w,tall=h,zpos=z,visible=1,rui='ui/basic_border_box.rpak')
BLANK=' '*50
def under(name,tag,wide,room=32):
    at=m.pin(name,'TOP_LEFT','TOP_LEFT')
    m.add(f'Row{tag}','RuiPanel',wide=wide,tall=BIG,zpos=1,visible=1,rui='ui/test_button.rpak',**at)
    m.add(f'Text{tag}','Label',xpos=-16,wide=wide-room,tall=BIG,zpos=2,visible=1,font=BIGFONT,labelText='',textAlignment='west',fgcolor_override='220 220 220 255',**at)
def big(name,wide,**k):
    """The game puts a button's text at its top, however tall the button is. So a tall one is the graphic, a text in its middle, and a button nobody sees over them (partyup_rows.nut)."""
    m.add(name,'BaseModHybridButton',style='RuiSmallButton',wide=wide,tall=BIG,zpos=4,labelText='',**k)
    under(name,name[3:],wide)
def bigswitch(name,convar,lst,wide,**k):
    """The same with a switch: what it's on is one of a few texts. Its own is blank, which leaves the room between the arrows."""
    m.add(name,'BaseModHybridButton',style='DialogListButton',wide=wide,tall=BIG,zpos=4,labelText='',ConVar=convar,_list=[(BLANK,v) for _,v in lst],**k)
    under(name,name[4:],wide,VALX+VALWIDE+32)
    for i,(text,v) in enumerate(lst):
        m.add(f'Val{name[4:]}{i}','Label',xpos=-VALX,wide=VALWIDE,tall=BIG,zpos=2,visible=0,font=BIGFONT,labelText=text,textAlignment='center',fgcolor_override='220 220 220 255',**m.pin(name,'TOP_RIGHT','TOP_RIGHT'))

# ---------------- Party
m=Menu('PartyUp: the Party page in the Large Layout. The last action shows the rest when there are more than fit.')
n=9
for i in range(n):
    p=dict(xpos=96,ypos=160) if i==0 else m.pin(f'BtnAction{i-1}')
    big(f'BtnAction{i}',552,scriptID=i,navUp=f'BtnAction{(i-1)%n}',navDown=f'BtnAction{(i+1)%n}',navRight='BtnSlot0',**({'tabPosition':1} if i==0 else {}),**p)
for i in range(n): m.add(f'DimAction{i}','ImagePanel',wide=552,tall=BIG,zpos=3,visible=0,scaleImage=1,image='vgui/HUD/white',drawColor='0 0 0 120',**m.pin(f'BtnAction{i}','TOP_LEFT','TOP_LEFT'))
X,WIDE=680,RIGHT-680
m.add('LblParty','Label',xpos=X,ypos=156,wide=WIDE,tall=44,visible=1,font='DefaultBold_33',allcaps=1,labelText='',fgcolor_override='245 245 245 255')
W,H,G=238,128,16
for i in range(8):
    x=X+(i%4)*(W+G); y=204+(i//4)*(H+40+G)
    plate(f'SlotBack{i}',x,y,W,H+40)
    at=m.pin(f'SlotBack{i}','TOP_LEFT','TOP_LEFT')
    m.add(f'SlotCard{i}','RuiPanel',wide=W,tall=H,visible=0,zpos=1,scaleImage=1,rui='ui/callsign_basic.rpak',**at)
    m.add(f'SlotName{i}','Label',ypos=-50,wide=W,tall=40,visible=0,zpos=2,font='Default_27',textAlignment='center',labelText='',fgcolor_override='245 245 245 255',**at)
    m.add(f'SlotState{i}','Label',ypos=-H,wide=W,tall=40,visible=1,zpos=2,font='Default_27',textAlignment='center',labelText='',**at)
    m.add(f'SlotFocus{i}','ImagePanel',wide=W,tall=H+40,visible=0,zpos=3,scaleImage=1,image='vgui/white',drawColor=GLOW,**at)
    m.add(f'BtnSlot{i}','BaseModHybridButton',wide=W,tall=H+40,visible=1,enabled=1,zpos=4,labelText='',scriptID=i,
          navLeft='BtnAction0' if i%4==0 else f'BtnSlot{i-1}',navRight=f'BtnSlot{min(i+1,7)}',navUp=f'BtnSlot{i-4 if i>3 else i}',navDown=f'BtnSlot{i+4 if i<4 else i}',**at)
Y=204+2*(H+40+G)
plate('InfoBack',X,Y,WIDE,184)
m.add('LblInfo0','Label',xpos=X+24,ypos=Y+14,wide=WIDE-48,tall=160,visible=1,zpos=1,wrap=1,font='Default_27',labelText='',textAlignment='north-west',fgcolor_override='235 235 235 255')
m.help(X,Y+200,WIDE,916-Y-200)
m.write('partyup_hub_large.menu','#PU_PARTY',large=True)

# ---------------- Settings
m=Menu('PartyUp: Party Settings in the Large Layout. The groups on the left, and what\'s in one of them on the right.')
X,WIDE=560,RIGHT-560
HELP=160+4*BIG+24
order=[]
def bigrow(i,name,convar,lst,above,**k):
    bigswitch(name,convar,lst,WIDE,**(dict(xpos=X,ypos=160) if not above else m.pin(above)),**k)
    order.append((i,name))
def bigwide(i,name,above,**k):
    big(name,WIDE,navLeft=f'BtnGroup{i}',**(dict(xpos=X,ypos=160) if not above else m.pin(above)),**k)
    order.append((i,name))
GROUPS=7
bigrow(0,'SwchFollow','party_follow',OFFON,None)
bigrow(0,'SwchDelay','party_follow_delay',[('#PU_PAGE_RIGHT_AWAY',0),('#PU_PAGE_4_SECONDS',4),('#PU_PAGE_8_SECONDS',8),('#PU_PAGE_15_SECONDS',15),('#PU_PAGE_30_SECONDS',30)],'SwchFollow')
bigrow(0,'SwchWait','party_wait',OFFON,'SwchDelay')
bigrow(0,'SwchAfk','party_afk',OFFON,'SwchWait')
bigrow(1,'SwchHud','party_hud',OFFON,None)
bigrow(1,'SwchMarkers','party_markers',OFFON,'SwchHud')
bigrow(1,'SwchCompact','party_compact',OFFON,'SwchMarkers')
bigrow(1,'SwchColorblind','party_colorblind',OFFON,'SwchCompact')
bigrow(2,'SwchLarge','party_large',[('#PU_PAGE_AUTO',0),('#SETTING_ON',1),('#SETTING_OFF',2)],None)
bigrow(2,'SwchDpad','party_dpad',OFFON,'SwchLarge')
bigwide(2,'BtnKeys','SwchDpad')
bigwide(2,'BtnSplit','BtnKeys')
bigrow(3,'SwchSounds','party_sounds',OFFON,None)
bigwide(3,'BtnVoice','SwchSounds')
bigrow(4,'SwchPrivate','party_private',OFFON,None)
bigrow(4,'SwchDnd','party_dnd',[('#SETTING_OFF',0),('#SETTING_ON',1),('#PU_COMMANDS_FAVORITES_ONLY',2)],'SwchPrivate')
bigrow(4,'SwchStreamer','party_streamer',OFFON,'SwchDnd')
bigrow(5,'SwchDiscord','party_discord',[('#SETTING_OFF',0),("#PU_PAGE_NEXT_TO_NORTHSTARS",1),('#PU_PAGE_PARTYUP_ONLY',2)],None)
bigrow(5,'SwchSong','party_song',OFFON,'SwchDiscord')
m.box('TxtName',xpos=X+12,ypos=160,wide=760,tall=BIG,maxchars=24,allowSpecialCharacters=1,navRight='BtnName')
big('BtnName',300,xpos=16,navLeft='TxtName',**m.pin('TxtName','TOP_LEFT','TOP_RIGHT'))
order+=[(6,'TxtName'),(6,'BtnName')]
for i in range(GROUPS):
    mine=[b for a,b in order if a==i]
    # Left and right change a switch, so up from the first one leads back to the list.
    for a,b in enumerate(mine): m.nav(b,Up=mine[a-1] if a else f'BtnGroup{i}',Down=mine[a+1] if a+1<len(mine) else f'BtnGroup{i}')
    m.group(i,mine+[p+(b[4:] if b[0]=='S' else b[3:]) for b in mine if b[0]!='T' for p in ('Row','Text')])
    big(f'BtnGroup{i}',430,scriptID=i,navRight=mine[0],navUp=f'BtnGroup{(i-1)%GROUPS}',navDown=f'BtnGroup{(i+1)%GROUPS}',**(dict(xpos=96,ypos=160,tabPosition=1) if i==0 else m.pin(f'BtnGroup{i-1}')))
m.help(X,HELP,WIDE,160+GROUPS*BIG-HELP)
m.write('partyup_settings_large.menu','#PU_HUB_PARTY_SETTINGS',large=True)

# ---------------- Split Screen
m=Menu('PartyUp: Split Screen in the Large Layout.')
WIDE=852
order=['SwchSplit','SwchLayout','SwchShare']
bigswitch('SwchSplit','party_split',OFFON,WIDE,xpos=96,ypos=160,tabPosition=1)
bigswitch('SwchLayout','party_split_layout',LAYOUTS,WIDE,**m.pin('SwchSplit'))
bigswitch('SwchShare','party_split_share',OFFON,WIDE,**m.pin('SwchLayout'))
for i in (2,3,4):
    y=160+3*BIG+12+(i-2)*BIG
    m.add(f'LblName{i}','Label',xpos=112,ypos=y,wide=220,tall=BIG-4,visible=1,font=BIGFONT,labelText='',textAlignment='west',fgcolor_override='220 220 220 255')
    m.box(f'TxtName{i}',xpos=340,ypos=y,wide=608,tall=BIG-4,maxchars=24,allowSpecialCharacters=1); order.append(f'TxtName{i}')
y=160+6*BIG+20
big('BtnForget',WIDE,xpos=96,ypos=y); order.append('BtnForget')
m.help(96,y+BIG+12,WIDE,946-y-BIG-12)
plate('HowBack',980,160,RIGHT-980,786)
m.add('LblHow','Label',xpos=1004,ypos=180,wide=RIGHT-980-48,tall=746,visible=1,zpos=1,wrap=1,font='Default_27',labelText='',textAlignment='north-west',fgcolor_override='245 245 245 255')
m.ring(order)
m.write('partyup_split_large.menu','#PU_SPLIT_SPLIT_SCREEN',large=True)

# ---------------- another player's page
m=Menu("PartyUp: the page of somebody else who plays on this screen, in the Large Layout.")
X,WIDE=680,RIGHT-680
order=['BtnPilot','BtnTitan','BtnTeam','BtnLeave']
for i,name in enumerate(order): big(name,552,navRight='SwchAim',**(m.pin(order[i-1]) if i else dict(xpos=96,ypos=160,tabPosition=1)))
m.help(96,160+4*BIG+24,552,916-160-4*BIG-24)
for i,(name,convar,lst) in enumerate(PAD):
    bigswitch('Swch'+name,'party_couch_'+convar,lst,WIDE,**(m.pin('Swch'+PAD[i-1][0]) if i else dict(xpos=X,ypos=160))); order.append('Swch'+name)
m.ring(order)
m.write('partyup_couch_large.menu',' ',large=True)

# ---------------- Voice Chat
m=Menu('PartyUp: Voice Chat in the Large Layout.')
LEFT=760
order=[]
def bigslider(name,convar,low,high,step,above,value):
    m.add(name,'SliderControl','SliderControl',wide=LEFT-90,tall=BIG,conCommand=convar,minValue=low,maxValue=high,stepSize=step,inverseFill=0,_sub=[f"""			BtnDropButton
			{{
				ControlName				BaseModHybridButton
				wide					{LEFT-90}
				tall					{BIG}
				labelText				""
				clip 					0
				autoResize				1
				pinCorner				0
				visible					1
				enabled					1
				style					SliderButton
				command					""
			}}"""],**m.pin(above)); order.append(name)
    under(name,name[3:],LEFT,LEFT-344)
    m.add(value,'Label',xpos=4,wide=84,tall=BIG,zpos=2,visible=1,font='Default_27',labelText='',textAlignment='west',fgcolor_override='220 220 220 255',**m.pin(name,'TOP_LEFT','TOP_RIGHT'))
bigswitch('SwchMode','party_voice',[('#SETTING_OFF',0),('#PU_PUSH_TO_TALK',1),('#PU_VOICE_ALWAYS_ON',2),('#PU_VOICE_MUTED',3)],LEFT,xpos=96,ypos=160,tabPosition=1); order.append('SwchMode')
big('BtnKeys',LEFT,navLeft='BtnKeys',navRight='BtnMic0',**m.pin('SwchMode')); order.append('BtnKeys')
bigslider('SldGain','party_voice_gain','0.0','3.0','0.05','BtnKeys','LblGain')
bigslider('SldThreshold','party_voice_threshold','0.0','100.0','1.0','SldGain','LblThreshold')
m.add('LblLevel','Label',xpos=-16,wide=360,tall=48,visible=1,font=BIGFONT,labelText='#PU_PAGE_MICROPHONE_LEVEL',textAlignment='west',fgcolor_override='220 220 220 255',**m.pin('SldThreshold'))
MX,MY=96+376,160+4*BIG+11
for nm,w,h,z,c in (('MeterBack',282,26,0,'255 255 255 36'),('MeterGate',73,26,1,'255 255 255 44'),('MeterHeard',10,16,2,'90 220 110 255'),('MeterQuiet',10,16,2,'176 176 176 255')):
    m.add(nm,'ImagePanel',xpos=MX,ypos=MY+(26-h)//2,wide=w,tall=h,zpos=z,visible=0 if z==2 else 1,scaleImage=1,image='vgui/HUD/white',drawColor=c)
big('BtnTest',LEFT,ypos=48,navLeft='BtnTest',navRight='BtnOut0',**m.pin('SldThreshold')); order.append('BtnTest')
bigslider('SldVolume','party_voice_volume','0.0','2.0','0.05','BtnTest','LblVolume')
m.help(96,724,LEFT,220)
m.add('LblStatus','Label',xpos=1130,ypos=62,wide=RIGHT-1130,tall=70,visible=1,wrap=1,font='Default_27',labelText='',textAlignment='north-west',fgcolor_override='255 200 110 255')
X,WIDE=890,RIGHT-890
def bigdevices(tag,title,y,back):
    m.add(f'Lbl{tag}Header','Label',xpos=X,ypos=y,wide=WIDE,tall=40,visible=1,font='DefaultBold_33',allcaps=1,labelText=title,fgcolor_override='245 245 245 255')
    for i in range(4):
        listrow(tag,i,WIDE,[(tag,dict(xpos=-16,wide=140,textAlignment='east',fgcolor_override='210 210 210 255',**m.pin(f'Btn{tag}{i}','RIGHT','RIGHT')))],WIDE-190,tall=BIG,fonts=('Default_27','Default_27'),
            visible=1 if i==0 else 0,navLeft=back,**(dict(xpos=X,ypos=y+44) if i==0 else m.pin(f'Btn{tag}{i-1}')))
        order.append(f'Btn{tag}{i}')
bigdevices('Mic','#PU_PAGE_MICROPHONE',152,'BtnKeys')
bigdevices('Out','#PU_PAGE_OUTPUT',554,'BtnTest')
m.ring(order)
m.write('partyup_voice_large.menu','#PU_SETTINGS_VOICE_CHAT',large=True)

# ---------------- Invite Friends and Servers
R=7
def arrows(x,y,w,back):
    m.c('A touch screen has no wheel to scroll with. These two are only there when there\'s more than fits.')
    plate('PlateUp',x,y,w,BIG); plate('PlateDown',x+w+16,y,w,BIG)
    big('BtnUp',w,xpos=x,ypos=y,navLeft=back,navRight='BtnDown',navUp='BtnUp',navDown='BtnUp')
    big('BtnDown',w,xpos=x+w+16,ypos=y,navLeft='BtnUp',navRight='BtnDown',navUp='BtnDown',navDown='BtnDown')
def biglist(tag,x,y,wide,labels,namewide,first,last):
    plate('ListBack',x-12,y-12,wide+24,R*BIG+24)
    for i in range(R):
        listrow(tag,i,wide,labels(i),namewide,tall=BIG,fonts=FONTS,visible=0,navUp=f'Btn{tag}{i-1}' if i else first,navDown=f'Btn{tag}{i+1}' if i<R-1 else last,navRight='BtnUp',**(dict(xpos=x,ypos=y) if i==0 else m.pin(f'Btn{tag}{i-1}')))
m=Menu('PartyUp: Invite Friends in the Large Layout.')
m.add('LblSearch','Label',xpos=108,ypos=160,wide=130,tall=72,visible=1,font='Default_34',labelText='#PU_PAGE_SEARCH',textAlignment='west',fgcolor_override='245 245 245 255')
m.box('TxtSearch',tabPosition=1,xpos=240,ypos=154,wide=708,tall=BIG,allowSpecialCharacters=0,navRight='BtnShow',navDown='BtnFriend0')
big('BtnShow',500,xpos=54,navLeft='TxtSearch',navDown='BtnFriend0',**m.pin('TxtSearch','TOP_LEFT','TOP_RIGHT'))
m.ends('Friends','BtnShow',xpos=108,ypos=268)
biglist('Friend',108,268,840,lambda i:[('Friend',dict(xpos=-16,wide=300,textAlignment='east',fgcolor_override='210 210 210 255',**m.pin(f'BtnFriend{i}','RIGHT','RIGHT')))],520,'FriendsTop','FriendsBottom')
m.add('LblCount','Label',xpos=108,ypos=880,wide=840,tall=36,visible=1,font='Default_27',labelText='',textAlignment='west',fgcolor_override='210 210 210 255')
m.help(990,256,RIGHT-990,230)
arrows(990,784,(RIGHT-990-16)//2,'BtnFriend6')
m.write('partyup_invite_large.menu','#PU_INVITE_FRIENDS',large=True)

m=Menu('PartyUp: servers with room for the whole party, in the Large Layout.')
m.add('LblSearch','Label',xpos=108,ypos=150,wide=130,tall=72,visible=1,font='Default_34',labelText='#PU_PAGE_SEARCH',textAlignment='west',fgcolor_override='245 245 245 255')
m.box('TxtSearch',tabPosition=1,xpos=240,ypos=144,wide=560,tall=BIG,allowSpecialCharacters=1,navRight='BtnRoom',navDown='BtnServer0')
big('BtnRoom',400,xpos=24,navDown='BtnServer0',navLeft='TxtSearch',navRight='BtnEmpty',**m.pin('TxtSearch','TOP_LEFT','TOP_RIGHT'))
big('BtnEmpty',400,xpos=16,navDown='BtnServer0',navLeft='BtnRoom',**m.pin('BtnRoom','TOP_LEFT','TOP_RIGHT'))
COL=[('Name','#PU_PAGE_SERVER',118,460,'west'),('Players','#PU_PAGE_PLAYERS',588,110,'center'),('Map','#PU_PAGE_MAP',712,220,'west'),('Mode','#PU_PAGE_MODE',940,216,'west')]
m.ends('Servers','BtnRoom',xpos=108,ypos=286)
for k,t,x,w,a in COL:
    m.add(f'LblHead{k}','Label',xpos=x,ypos=238,wide=w,tall=34,visible=1,font='Default_21',allcaps=1,labelText=t,textAlignment=a,fgcolor_override='210 210 210 255')
biglist('Server',108,286,1048,lambda i:[(k,dict(xpos=108-x,wide=w,textAlignment=a,fgcolor_override='220 220 220 255',**m.pin(f'BtnServer{i}','TOP_LEFT','TOP_LEFT'))) for k,t,x,w,a in COL[1:]],460,'ServersTop','ServersBottom')
m.add('LblCount','Label',xpos=108,ypos=896,wide=1048,tall=36,visible=1,font='Default_27',labelText='',textAlignment='west',fgcolor_override='210 210 210 255')
X,Y=1188,274; W=RIGHT-X; H=W*297//516
plate('DetailsBack',X,Y,W,520)
m.add('MapImage','RuiPanel',xpos=X,ypos=Y,wide=W,tall=H,visible=0,scaleImage=1,zpos=1,rui='ui/basic_menu_image.rpak')
m.add('LblMap','Label',xpos=X+16,ypos=Y+H-53,wide=W-32,tall=50,visible=1,zpos=2,font='Default_43_DropShadow',allcaps=1,labelText='',textAlignment='east',fgcolor_override='255 255 255 255')
m.add('LblMode','Label',xpos=X+16,ypos=Y+H-87,wide=W-32,tall=36,visible=1,zpos=2,font='Default_28_DropShadow',allcaps=1,labelText='',textAlignment='east',fgcolor_override='255 255 255 255')
m.add('LblName','Label',xpos=X+16,ypos=Y+H+13,wide=W-32,tall=66,visible=1,zpos=2,wrap=1,font='Default_27',labelText='',textAlignment='north-west',fgcolor_override='245 245 245 255')
m.add('LblDetails','Label',xpos=X+16,ypos=Y+H+81,wide=W-32,tall=144,visible=1,zpos=2,wrap=1,font='Default_21',labelText='',textAlignment='north-west',fgcolor_override='210 210 210 255')
arrows(X,802,(W-16)//2,'BtnServer6')
m.write('partyup_servers_large.menu','#PU_SERVERS_SERVERS',large=True)

# ---------------- Quick chat wheel
m=Menu('PartyUp: quick chat in the Large Layout.')
UP=34 # room for the footer
plate('TitleBack','c-220',486-UP,440,100)
m.add('LblTitle','Label',zpos=1,xpos='c-210',ypos=494-UP,wide=420,tall=50,visible=1,font='DefaultBold_43',allcaps=1,labelText='#PU_PAGE_PARTY_CHAT',textAlignment='center',fgcolor_override='245 245 245 255')
m.add('LblHint','Label',zpos=1,xpos='c-210',ypos=542-UP,wide=420,tall=36,visible=1,font='Default_21',labelText='',textAlignment='center',fgcolor_override='230 230 230 255')
pos=[(0,-330),(400,-206),(470,-52),(400,102),(0,226),(-400,102),(-470,-52),(-400,-206)]
for i,(x,y) in enumerate(pos):
    y-=UP; cx=x-195; plate(f'LineBack{i}',f'c{cx-10:+d}',534+y,410,BIG+12)
    near=lambda *to: f'BtnLine{(i+to[0])%8}' if to else f'BtnLine{i}'
    way=dict(navUp=near() if i==0 else near(-1 if i<5 else 1),navDown='TxtMessage' if i==4 else near(1 if i<4 else -1),navRight=near() if i in (1,2,3) else near(1 if i in (0,7,6) else -1),navLeft=near() if i in (5,6,7) else near(-1 if i in (0,1,2) else 1))
    big(f'BtnLine{i}',390,scriptID=i,**({'tabPosition':1} if i==0 else {}),xpos=f'c{cx:+d}',ypos=540+y,**way)
plate('TxtBack','c-510',862-UP,1020,96)
m.add('BtnMiddle','RuiButton',xpos='c0',ypos=540,wide=0,tall=0,visible=1,enabled=1,labelText='')
m.box('TxtMessage',xpos='c-498',ypos=868-UP,wide=780,tall=BIG,maxchars=200,allowSpecialCharacters=1,navUp='BtnLine4',navRight='BtnSend')
big('BtnSend',204,xpos=10,navUp='BtnLine4',navLeft='TxtMessage',**m.pin('TxtMessage','TOP_LEFT','TOP_RIGHT'))
m.write('partyup_wheel_large.menu','',205,large=True)

# ---------------- the buttons at the bottom. Their names and classes are the game's, so its scripts fill them in.
m=Menu('')
m.add('PinFrame','Label',xpos=0,ypos=0,wide='%100',tall=BIG,labelText='')
for i in range(8):
    m.add(f'FooterSizer{i}','Label','FooterSizer',scriptID=i,**(dict(xpos=-1,ypos=-1,**m.pin('PinFrame','TOP_RIGHT','BOTTOM_LEFT')) if i==0 else m.pin('FooterSizer0','TOP_RIGHT','TOP_RIGHT')))
SIDE=28 # a plate is this much wider than its text, on both sides (partyup_layout.nut)
for i in range(8):
    m.add(f'RuiFooterButton{i}','RuiButton','RuiFooterButton',scriptID=i,**(dict(xpos=-96-SIDE,ypos=-(BIG-36)//2,**m.pin('PinFrame','TOP_LEFT','TOP_LEFT')) if i==0 else dict(xpos=2*SIDE+16,**m.pin(f'RuiFooterButton{i-1}','TOP_LEFT','TOP_RIGHT'))))
    m.add(f'FooterTap{i}','BaseModHybridButton',style='RuiSmallButton',scriptID=i,wide=120,tall=BIG,zpos=5,visible=0,labelText='',xpos=SIDE,**m.pin(f'RuiFooterButton{i}','LEFT','LEFT'))
    at=m.pin(f'FooterTap{i}','TOP_LEFT','TOP_LEFT')
    m.add(f'FooterPlate{i}','RuiPanel',wide=120,tall=BIG,zpos=1,visible=0,rui='ui/basic_border_box.rpak',**at)
    m.add(f'FooterGlow{i}','ImagePanel',wide=120,tall=BIG,zpos=2,visible=0,scaleImage=1,image='vgui/white',drawColor=GLOW,**at)
os.makedirs(OUT+'panels',exist_ok=True)
open(OUT+'panels/partyup_footer_large.res','w',encoding='utf-8',newline='\n').write('"resource/ui/menus/panels/partyup_footer_large.res"\n{\n'+'\n\n'.join(m.o).replace('\n\t\t','\n\t')[1:]+'\n}\n')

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
def boxes(*names): return ''.join(f'\n\n\t\t{n}\n\t\t{{\n\t\t\tbgcolor_override\t\t"{BOX}"\n\t\t}}' for n in names)
def screen(rel,*box,z=-1,more=''):
    m=Menu(''); m.c('PartyUp: dark enough to read on any lobby, snow included.')
    m.add('PartyUpShade','ImagePanel',wide='%100',tall='%100',zpos=z,visible=1,scaleImage=1,image='vgui/HUD/white',drawColor='0 0 0 234')
    if box:
        x,y,w,h=box
        m.c("The match lobby's chat, on this screen too.")
        m.add('PartyUpChat','CBaseHudChat','ChatBox',xpos=x,ypos=y,wide=w,tall=h,zpos=5,visible=1,enabled=1,destination='match',messageModeAlwaysOn=1)
    patch(rel,block(m)+more,True)
screen('map_select.menu',1500,470,330,470,more=boxes('BtnMapsSearch'))
screen('mode_select.menu',740,846,860,110,more=boxes('BtnModeSearch'))
screen('custom_match_settings.menu',96,828,1000,140,more=boxes(*(f'TextEntrySetting{i}' for i in range(48))))
screen('custom_match_settings_categories.menu',96,828,1000,140)
JOIN=Menu('')
JOIN.c('Over the team list: how to join on this screen. Next to Start Match: help for everybody who plays there (partyup_couch.nut).')
JOIN.add('PartyUpHint','Label',xpos=612,ypos=150,wide=1000,tall=40,visible=0,font='Default_26',labelText='',textAlignment='west',fgcolor_override='245 245 245 255')
JOIN.add('PartyUpJoin','Label',xpos=0,ypos=0,wide=500,tall=40,visible=0,font='Default_26',labelText='',textAlignment='center',fgcolor_override='245 245 245 255',**JOIN.pin('MatchFriendliesPanel','BOTTOM_LEFT','TOP_LEFT'))
screen('private_lobby.menu',more='\n\n'+block(JOIN))
screen('mousekeyboardbindings.menu')
# The game's settings, and what Northstar adds to the menus. Theirs have panels of their own at -1.
# The password's box you type in is invisible: the one under it shows the stars.
for rel,*typed in (('video','TextEntrySldFOV','TextEntryAdaptiveRes'),('audio_video',),('controls','TextEntryMouseSensitivity','TextEntryMouseSensitivityZoomed'),('controls_advanced_look',),('gamepadlayout',),('advanced_hud',),
        ('server_browser','BtnServerSearch'),('connect_password','EnterPasswordBoxDummy'),('mod_settings','BtnModsSearch'),('modlist','BtnModsSearch')):
    screen(rel+'.menu',z=-2,more=boxes(*typed))
screen('audio.menu',z=-2,more=AUDIO)
print('Wrote the pages.')
