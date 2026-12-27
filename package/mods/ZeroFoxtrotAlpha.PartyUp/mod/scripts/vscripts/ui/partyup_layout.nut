untyped
// PartyUp's pages come in two sizes: the normal one, and the Large Layout for a small screen you touch
// or one across the room. Both have the same names for what's on them, so a page's script works with
// either (tools/pages.py makes the two). Only the size in use is loaded, and the other one once you
// switch to it.

global function PartyUp_AddMenu
global function PartyUp_PageIsNew
global function PartyUp_OnButton
global function PartyUp_OnMenu
global function PartyUp_Footer
global function PartyUp_CountRows
global function PartyUp_LayoutIsLarge
global function PartyUp_LayoutThink
global function PartyUp_MoreWord

const int LARGE_AUTO = 0
const int LARGE_ON = 1
const int FOOTERS = 8 // the most the game shows
const int FOOTER_SIDE = 28 // what's next to the text on both sides (SIDE in tools/pages.py)
const float LAYOUT_SETTLE = 0.4 // on the way from Auto to Off you pass On

struct Page
{
	string name
	asset normal
	asset large
	void functionref() init
	var normalMenu
	var largeMenu
}

struct
{
	array<Page> pages
	bool large = false
	bool couch = false
	bool isNew = true // the page that's being set up was just made
	float changedAt = -1.0
	bool drawing = false
} file

bool function PartyUp_WantsLarge()
{
	int choice = GetConVarInt( "party_large" )
	return choice == LARGE_ON || ( choice == LARGE_AUTO && file.couch )
}

// init runs when the page is made, and again each time the layout changes to it: it looks up what's on
// the page. What it adds with the functions below is only added the first time.
void function PartyUp_AddMenu( string name, asset normal, asset large, void functionref() init )
{
	if ( file.pages.len() == 0 )
	{
		PartyUp_SharedInit()
		file.couch = PU_Couch()
		file.large = PartyUp_WantsLarge()
	}
	Page page
	page.name = name
	page.normal = normal
	page.large = large
	page.init = init
	file.pages.append( page )
	PartyUp_MakePage( page, init )
}

void function PartyUp_MakePage( Page page, void functionref() init )
{
	AddMenu( page.name, file.large ? page.large : page.normal, init )
	if ( !file.large )
	{
		page.normalMenu = GetMenu( page.name )
		return
	}
	page.largeMenu = GetMenu( page.name )
	var footer = Hud_GetChild( page.largeMenu, "FooterButtons" )
	for ( int i = 0; i < FOOTERS; i++ )
	{
		var tap = Hud_GetChild( footer, "FooterTap" + i )
		Hud_AddEventHandler( tap, UIE_CLICK, PartyUp_FooterTapped )
		PartyUp_ClickAfterTyping( tap, PartyUp_FooterTapped )
		Hud_AddEventHandler( tap, UIE_GET_FOCUS, PartyUp_FooterLit )
		Hud_AddEventHandler( tap, UIE_LOSE_FOCUS, PartyUp_FooterUnlit )
	}
	if ( !file.drawing )
		thread PartyUp_LargeDraw()
	file.drawing = true
}

bool function PartyUp_PageIsNew()
{
	return file.isNew
}

void function PartyUp_OnButton( var button, int event, void functionref( var ) func )
{
	if ( !file.isNew )
		return
	AddButtonEventHandler( button, event, func )
	if ( event == UIE_CLICK )
		PartyUp_ClickAfterTyping( button, func )
}

void function PartyUp_OnMenu( var menu, int event, void functionref() func )
{
	if ( file.isNew )
		AddMenuEventHandler( menu, event, func )
}

void function PartyUp_Footer( var menu, int input, string gamepadLabel, string mouseLabel = "", void functionref( var ) func = null, bool functionref() condition = null )
{
	if ( file.isNew )
		AddMenuFooterOption( menu, input, gamepadLabel, mouseLabel, func, condition )
}

bool function PartyUp_LayoutIsLarge()
{
	return file.large
}

// Under a list with more than fits.
string function PartyUp_MoreWord()
{
	return file.large ? "" : " " + Localize( "#PU_LAYOUT_SCROLL_FOR_MORE" )
}

// How many of a list's rows this size of the page has.
int function PartyUp_CountRows( var menu, string row )
{
	int rows = 0
	while ( Hud_HasChild( menu, row + rows ) )
		rows++
	return rows
}

// ---------------------------------------------------------------- switching

void function PartyUp_LayoutThink()
{
	if ( PartyUp_WantsLarge() == file.large )
	{
		file.changedAt = -1.0
		return
	}
	if ( file.changedAt < 0.0 || Time() < file.changedAt )
		file.changedAt = Time()
	if ( Time() - file.changedAt < LAYOUT_SETTLE || ( uiGlobal.activeMenu != null && IsDialog( uiGlobal.activeMenu ) ) )
		return
	file.changedAt = -1.0
	PartyUp_SwitchLayout()
}

// The page you're on changes in front of you, with the same thing highlighted.
void function PartyUp_SwitchLayout()
{
	var front = uiGlobal.activeMenu
	string open = ""
	string focus = ""
	foreach ( page in file.pages )
	{
		if ( front != null && GetMenu( page.name ) == front )
			open = page.name
	}
	if ( open != "" )
	{
		var focused = GetFocus()
		focus = focused == null ? "" : Hud_GetHudName( focused )
		CloseMenuWrapper( front )
	}

	file.large = !file.large
	foreach ( page in file.pages )
	{
		var before = GetMenu( page.name )
		var menu = file.large ? page.largeMenu : page.normalMenu
		file.isNew = menu == null
		if ( file.isNew )
		{
			PartyUp_MakePage( page, page.init )
			menu = GetMenu( page.name )
			PartyUp_FooterInit( menu )
			PartyUp_LobbyNewPage( menu )
		}
		else
			uiGlobal.menus[ page.name ] <- menu
		for ( int i = 0; i < uiGlobal.menuStack.len(); i++ )
		{
			if ( uiGlobal.menuStack[ i ] == before )
				uiGlobal.menuStack[ i ] = menu
		}
		page.init()
	}
	file.isNew = false

	if ( open == "" )
		return
	uiGlobal.activeMenu = GetMenu( open )
	OpenMenuWrapper( uiGlobal.activeMenu, true )
	if ( open == "PartyUpSettingsMenu" )
		PartyUp_SettingsShow( focus )
	if ( focus != "" && Hud_HasChild( uiGlobal.activeMenu, focus ) )
	{
		var same = Hud_GetChild( uiGlobal.activeMenu, focus )
		if ( Hud_IsVisible( same ) )
			Hud_SetFocused( same )
	}
}

// What the game does for every page's footer when it starts.
void function PartyUp_FooterInit( var menu )
{
	foreach ( sizer in GetElementsByClassname( menu, "FooterSizerClass" ) )
		Hud_EnableKeyBindingIcons( sizer )
	foreach ( button in GetElementsByClassname( menu, "RuiFooterButtonClass" ) )
		Hud_AddEventHandler( button, UIE_CLICK, PartyUp_FooterClicked )
}

bool function PartyUp_FooterDoesSomething( var button )
{
	var menu = uiGlobal.activeMenu
	return menu != null && "input" in button.s && expect int( button.s.input ) in uiGlobal.menuData[ menu ].registeredInput
}

void function PartyUp_FooterClicked( var button )
{
	if ( PartyUp_FooterDoesSomething( button ) )
		uiGlobal.menuData[ uiGlobal.activeMenu ].registeredInput[ expect int( button.s.input ) ]( button )
}

// ---------------------------------------------------------------- the Large Layout, while it's open

// The game's footer is 36 high, with texts it measures every frame. In the Large Layout there's a
// plate around each of them, with a button over it that's big enough for a finger.
void function PartyUp_LargeDraw()
{
	for ( ;; )
	{
		WaitFrame()
		var menu = uiGlobal.activeMenu
		if ( !file.large || menu == null )
			continue
		foreach ( page in file.pages )
		{
			if ( page.largeMenu != menu )
				continue
			PartyUp_DrawRows()
			PartyUp_DrawSwitches( menu )
			PartyUp_FooterDraw( Hud_GetChild( menu, "FooterButtons" ) )
		}
	}
}

void function PartyUp_FooterDraw( var footer )
{
	int side = int( ContentScaledX( FOOTER_SIDE ) )
	for ( int i = 0; i < FOOTERS; i++ )
	{
		var button = Hud_GetChild( footer, "RuiFooterButton" + i )
		var tap = Hud_GetChild( footer, "FooterTap" + i )
		bool used = Hud_IsVisible( button ) && PartyUp_FooterDoesSomething( button )
		int wide = Hud_GetWidth( button ) + 2 * side
		if ( used == Hud_IsVisible( tap ) && ( !used || wide == Hud_GetWidth( tap ) ) )
			continue
		array<var> parts = [ tap, Hud_GetChild( footer, "FooterPlate" + i ) ]
		foreach ( part in parts )
		{
			Hud_SetVisible( part, used )
			Hud_SetWidth( part, wide )
		}
		Hud_SetWidth( Hud_GetChild( footer, "FooterGlow" + i ), wide )
		if ( !used )
			Hud_Hide( Hud_GetChild( footer, "FooterGlow" + i ) )
	}
}

var function PartyUp_FooterPart( var tap, string part )
{
	return Hud_GetChild( Hud_GetChild( uiGlobal.activeMenu, "FooterButtons" ), part + Hud_GetScriptID( tap ) )
}

void function PartyUp_FooterTapped( var tap )
{
	if ( uiGlobal.activeMenu != null )
		PartyUp_FooterClicked( PartyUp_FooterPart( tap, "RuiFooterButton" ) )
}

void function PartyUp_FooterLit( var tap )
{
	if ( uiGlobal.activeMenu == GetParentMenu( tap ) )
		Hud_Show( PartyUp_FooterPart( tap, "FooterGlow" ) )
}

void function PartyUp_FooterUnlit( var tap )
{
	if ( uiGlobal.activeMenu == GetParentMenu( tap ) )
		Hud_Hide( PartyUp_FooterPart( tap, "FooterGlow" ) )
}
