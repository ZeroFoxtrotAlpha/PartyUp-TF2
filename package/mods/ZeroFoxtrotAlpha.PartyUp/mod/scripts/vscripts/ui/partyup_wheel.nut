untyped
// Quick chat: eight lines in a ring (click one, or press 1 to 8) and a box for your own message.
// Opened with the Party Quick Chat and Party Chat keys, in a match or in the lobby.

global function PartyUp_AddWheelMenu
global function PartyUp_OpenWheel

const int WHEEL_LINES = 8

struct
{
	var menu
	var textBox
	bool typing = false
	bool open = false
	array<void functionref( var )> keyFuncs
} file

void function PartyUp_AddWheelMenu()
{
	AddMenu( "PartyUpWheelMenu", $"resource/ui/menus/partyup_wheel.menu", PartyUp_InitWheelMenu )
}

void function PartyUp_InitWheelMenu()
{
	file.menu = GetMenu( "PartyUpWheelMenu" )
	file.textBox = Hud_GetChild( file.menu, "TxtMessage" )

	array<string> lines = PartyUp_QuickChat()
	for ( int i = 0; i < WHEEL_LINES; i++ )
	{
		var button = Hud_GetChild( file.menu, "BtnLine" + i )
		Hud_SetText( button, ( i + 1 ) + "   " + lines[ i ] )
		AddButtonEventHandler( button, UIE_CLICK, PartyUp_WheelLineClicked )
		file.keyFuncs.append( PartyUp_WheelKey( i ) )
	}
	Hud_SetText( Hud_GetChild( file.menu, "BtnSend" ), "Send" )
	AddButtonEventHandler( Hud_GetChild( file.menu, "BtnSend" ), UIE_CLICK, PartyUp_WheelSend )

	AddMenuEventHandler( file.menu, eUIEvent.MENU_OPEN, PartyUp_WheelOpened )
	AddMenuEventHandler( file.menu, eUIEvent.MENU_CLOSE, PartyUp_WheelClosed )
	AddMenuFooterOption( file.menu, BUTTON_A, "#A_BUTTON_SELECT" )
	AddMenuFooterOption( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
}

void functionref( var ) function PartyUp_WheelKey( int line )
{
	return void function( var button ) : ( line )
	{
		// The number keys type into the message box while you're writing.
		if ( GetFocus() != file.textBox )
			PartyUp_WheelPick( line )
	}
}

array<int> function PartyUp_WheelKeys()
{
	return [ KEY_1, KEY_2, KEY_3, KEY_4, KEY_5, KEY_6, KEY_7, KEY_8 ]
}

// typing: straight to the message box.
void function PartyUp_OpenWheel( bool typing )
{
	if ( !PartyUp_GetStatus().inParty )
	{
		PU_LocalNotice( "You're not in a party. Start one from the Party page." )
		return
	}
	if ( uiGlobal.activeMenu == file.menu || ( uiGlobal.activeMenu != null && IsDialog( uiGlobal.activeMenu ) ) )
		return
	file.typing = typing
	AdvanceMenu( file.menu )
}

void function PartyUp_WheelOpened()
{
	UI_SetPresentationType( ePresentationType.NO_MODELS )
	Hud_SetText( file.textBox, "" )
	Hud_SetText( Hud_GetChild( file.menu, "LblHint" ), "Pick a line, press 1 to 8, or type your own below" )
	if ( !file.open )
	{
		file.open = true
		foreach ( i, key in PartyUp_WheelKeys() )
			RegisterButtonPressedCallback( key, file.keyFuncs[ i ] )
		RegisterButtonPressedCallback( KEY_ENTER, PartyUp_WheelSend )
	}
	if ( file.typing )
		thread PartyUp_WheelFocusBox()
}

// The game puts the focus on the first button right after opening a menu, so go after that.
void function PartyUp_WheelFocusBox()
{
	WaitFrame()
	if ( uiGlobal.activeMenu == file.menu )
		Hud_SetFocused( file.textBox )
}

void function PartyUp_WheelClosed()
{
	if ( !file.open )
		return
	file.open = false
	foreach ( i, key in PartyUp_WheelKeys() )
		DeregisterButtonPressedCallback( key, file.keyFuncs[ i ] )
	DeregisterButtonPressedCallback( KEY_ENTER, PartyUp_WheelSend )
}

void function PartyUp_WheelLineClicked( var button )
{
	PartyUp_WheelPick( int( Hud_GetScriptID( button ) ) )
}

void function PartyUp_WheelPick( int line )
{
	if ( uiGlobal.activeMenu != file.menu )
		return
	CloseActiveMenu()
	PartyUp_SayQuick( line )
}

void function PartyUp_WheelSend( var button )
{
	string text = strip( Hud_GetUTF8Text( file.textBox ) )
	if ( uiGlobal.activeMenu != file.menu || text == "" )
		return
	CloseActiveMenu()
	if ( !PU_Say( text ) )
		PU_LocalNotice( "You're not in a party." )
}
