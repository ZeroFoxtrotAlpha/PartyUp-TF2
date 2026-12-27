untyped
// Quick chat: eight lines in a ring (click one, or press 1 to 8) and a box for your own message.
// Opened with the Party Quick Chat and Party Chat keys, in a match or in the lobby.
//
// On a controller, D-pad Right does both of the party's jobs in a match (cl_partyup_hud.nut listens
// for it): a tap pings where you're looking, and holding it opens the ring. The right stick picks a
// line, letting go sends it, and in the middle nothing is sent. The left stick, the D-pad and A work
// like on any other page, so the ring can also be used without holding anything.

global function PartyUp_AddWheelMenu
global function PartyUp_OpenWheel
global function PartyUp_PadDown
global function PartyUp_PadUp

const int WHEEL_LINES = 8
const float PAD_TAP = 0.25 // longer than this and it's a hold
const float STICK_OUT = 0.6 // how far the stick has to go to pick a line
const float STICK_GRACE = 0.15 // the stick often springs back a moment before the D-pad is let go

struct
{
	var menu
	var textBox
	bool typing = false
	bool open = false
	array<void functionref( var )> keyFuncs

	int press = 0 // counts them, so an old one's timer does nothing
	bool pressed = false // D-pad Right is down, and it isn't a hold yet
	bool holding = false // it's a hold, and it goes on
	bool byHold = false // the ring was opened by holding
	int aimed = -1 // the line the right stick points at
	float aimedAt = 0.0
} file

void function PartyUp_AddWheelMenu()
{
	PartyUp_AddMenu( "PartyUpWheelMenu", $"resource/ui/menus/partyup_wheel.menu", $"resource/ui/menus/partyup_wheel_large.menu", PartyUp_InitWheelMenu )
}

void function PartyUp_InitWheelMenu()
{
	RegisterSignal( "PartyUpWheelClosed" )
	file.menu = GetMenu( "PartyUpWheelMenu" )
	file.textBox = Hud_GetChild( file.menu, "TxtMessage" )

	for ( int i = 0; i < WHEEL_LINES; i++ )
	{
		PartyUp_OnButton( Hud_GetChild( file.menu, "BtnLine" + i ), UIE_CLICK, PartyUp_WheelLineClicked )
		if ( file.keyFuncs.len() == i )
			file.keyFuncs.append( PartyUp_WheelKey( i ) )
	}
	PartyUp_ButtonText( Hud_GetChild( file.menu, "BtnSend" ), Localize( "#PU_WHEEL_SEND" ) )
	PartyUp_OnButton( Hud_GetChild( file.menu, "BtnSend" ), UIE_CLICK, PartyUp_WheelSend )

	PartyUp_OnMenu( file.menu, eUIEvent.MENU_OPEN, PartyUp_WheelOpened )
	PartyUp_OnMenu( file.menu, eUIEvent.MENU_CLOSE, PartyUp_WheelClosed )
	PartyUp_Footer( file.menu, BUTTON_A, "#A_BUTTON_SELECT" )
	PartyUp_Footer( file.menu, BUTTON_X, Localize( "#PU_WHEEL_X_BUTTON_MUTE_MICROPHONE" ), PartyUp_WheelMicWord( Localize( "#PU_WHEEL_MUTE_MICROPHONE" ) ), PartyUp_WheelMic, PartyUp_MicIsOn )
	PartyUp_Footer( file.menu, BUTTON_X, Localize( "#PU_WHEEL_X_BUTTON_UNMUTE_MICROPHONE" ), PartyUp_WheelMicWord( Localize( "#PU_WHEEL_UNMUTE_MICROPHONE" ) ), PartyUp_WheelMic, PartyUp_MicIsMuted )
	PartyUp_Footer( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
	PartyUp_OnInputChange( file.menu, PartyUp_WheelLabels )
}

// With a mouse and keyboard that's a key. A touch screen has none, so there it's in the footer, too.
string function PartyUp_WheelMicWord( string text )
{
	return PartyUp_LayoutIsLarge() ? text : ""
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
	file.byHold = false
	if ( !PartyUp_GetStatus().inParty )
	{
		PU_LocalNotice( Localize( "#PU_YOURE_NOT_IN_A_PARTY" ) )
		return
	}
	file.typing = typing
	PartyUp_OpenPage( "PartyUpWheelMenu" )
}

void function PartyUp_WheelOpened()
{
	UI_SetPresentationType( ePresentationType.NO_MODELS )
	Hud_SetText( file.textBox, "" )
	file.aimed = -1
	array<string> writing = [ "TxtBack", "TxtMessage" ]
	foreach ( name in writing )
	{
		Hud_SetVisible( Hud_GetChild( file.menu, name ), !file.byHold )
		Hud_SetEnabled( Hud_GetChild( file.menu, name ), !file.byHold )
	}
	PartyUp_ShowButton( Hud_GetChild( file.menu, "BtnSend" ), !file.byHold )
	PartyUp_WheelLabels()
	if ( !file.open )
	{
		file.open = true
		foreach ( i, key in PartyUp_WheelKeys() )
			RegisterButtonPressedCallback( key, file.keyFuncs[ i ] )
		RegisterButtonPressedCallback( KEY_ENTER, PartyUp_WheelSend )
		RegisterButtonReleasedCallback( BUTTON_DPAD_RIGHT, PartyUp_WheelPadUp )
	}
	thread PartyUp_WheelThink()
}

void function PartyUp_WheelLabels()
{
	// The numbers are keys on a keyboard.
	bool keys = !IsControllerModeActive() && !PartyUp_LayoutIsLarge()
	array<string> lines = PartyUp_QuickChat()
	for ( int i = 0; i < WHEEL_LINES; i++ )
		PartyUp_ButtonText( Hud_GetChild( file.menu, "BtnLine" + i ), keys ? ( i + 1 ) + "   " + lines[ i ] : lines[ i ] )
	string hint = keys ? Localize( "#PU_WHEEL_PICK_A_LINE_PRESS_1" ) : Localize( "#PU_WHEEL_PICK_A_LINE_OR_TYPE" )
	Hud_SetText( Hud_GetChild( file.menu, "LblHint" ), file.byHold ? Localize( "#PU_WHEEL_LET_GO_TO_SEND_OR" ) : hint )
}

void function PartyUp_WheelClosed()
{
	Signal( uiGlobal.signalDummy, "PartyUpWheelClosed" )
	file.byHold = false
	file.typing = false
	if ( !file.open )
		return
	file.open = false
	foreach ( i, key in PartyUp_WheelKeys() )
		DeregisterButtonPressedCallback( key, file.keyFuncs[ i ] )
	DeregisterButtonPressedCallback( KEY_ENTER, PartyUp_WheelSend )
	DeregisterButtonReleasedCallback( BUTTON_DPAD_RIGHT, PartyUp_WheelPadUp )
}

// The right stick, while the ring is open.
void function PartyUp_WheelThink()
{
	Signal( uiGlobal.signalDummy, "PartyUpWheelClosed" )
	EndSignal( uiGlobal.signalDummy, "PartyUpWheelClosed" )

	// The game puts the focus on the first button right after opening a menu, so go after that.
	WaitFrame()
	if ( file.byHold && !file.holding )
	{
		CloseActiveMenu() // let go before the ring was even there
		return
	}
	if ( file.typing )
	{
		Hud_SetFocused( file.textBox )
		PartyUp_KeyboardFor( file.textBox )
	}

	var middle = Hud_GetChild( file.menu, "BtnMiddle" )
	for ( ;; )
	{
		if ( IsControllerModeActive() )
		{
			int line = PartyUp_WheelStick()
			if ( line >= 0 )
			{
				file.aimed = line
				file.aimedAt = Time()
			}
			else if ( Time() - file.aimedAt > STICK_GRACE )
				file.aimed = -1
			var spot = file.aimed >= 0 ? Hud_GetChild( file.menu, "BtnLine" + file.aimed ) : middle
			if ( ( file.byHold || file.aimed >= 0 ) && GetFocus() != spot )
				Hud_SetFocused( spot )
		}
		WaitFrame()
	}
}

// The line the right stick points at, or -1. Straight up is the first one, and they go around clockwise.
int function PartyUp_WheelStick()
{
	float x = InputGetAxis( ANALOG_RIGHT_X )
	float y = InputGetAxis( ANALOG_RIGHT_Y ) // up is -1
	if ( x * x + y * y < STICK_OUT * STICK_OUT )
		return -1
	float angle = atan2( x, -y ) * 180.0 / PI
	return int( ( angle + 360.0 + 180.0 / WHEEL_LINES ) * WHEEL_LINES / 360.0 ) % WHEEL_LINES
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
		PU_LocalNotice( Localize( "#PU_YOURE_NOT_IN_A_PARTY_2" ) )
}

void function PartyUp_WheelMic( var button )
{
	PartyUp_ToggleMic()
	UpdateFooterOptions() // the other of the two
}

// ---------------------------------------------------------------- D-pad Right

void function PartyUp_PadDown()
{
	file.pressed = false
	file.holding = false
	if ( uiGlobal.activeMenu != null || !GetConVarBool( "party_dpad" ) || PartyUp_GetStatus().inParty != true )
		return
	file.pressed = true
	file.press++
	thread PartyUp_PadHeld( file.press )
}

void function PartyUp_PadHeld( int press )
{
	wait PAD_TAP
	if ( !file.pressed || press != file.press )
		return
	file.pressed = false
	if ( uiGlobal.activeMenu != null )
		return
	file.holding = true
	PartyUp_OpenWheel( false )
	file.byHold = true
}

void function PartyUp_PadUp()
{
	if ( file.pressed )
	{
		file.pressed = false
		if ( uiGlobal.activeMenu == null && PartyUp_InMatch() )
			RunClientScript( "PartyUp_MarkAim" )
		return
	}
	if ( !file.holding )
		return
	file.holding = false
	if ( uiGlobal.activeMenu != file.menu || !file.byHold )
		return
	if ( file.aimed >= 0 )
		PartyUp_WheelPick( file.aimed )
	else
		CloseActiveMenu()
}

void function PartyUp_WheelPadUp( var button )
{
	PartyUp_PadUp()
}
