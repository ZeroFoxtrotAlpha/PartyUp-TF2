untyped
// Steam's on-screen keyboard. It opens when you pick a text box, with A, a click or a tap, and goes
// away with the page. That's only on a Steam Deck and in Big Picture: the Steam helper knows, and
// does nothing anywhere else.
//
// And the first click after typing: the game only leaves the text box with it. On PartyUp's pages it
// counts, so Send is one tap and not two.

global function PartyUp_KeyboardInit
global function PartyUp_KeyboardFor
global function PartyUp_KeyboardThink
global function PartyUp_IsTextBox
global function PartyUp_ClickAfterTyping

struct
{
	var menu // the page it was opened on
	table<var, void functionref( var )> clicks // what PartyUp's own buttons do
} file

void function PartyUp_KeyboardInit()
{
	RegisterButtonPressedCallback( BUTTON_A, PartyUp_MaybeTextBox )
	RegisterButtonPressedCallback( MOUSE_LEFT, PartyUp_MouseDown )
}

void function PartyUp_ClickAfterTyping( var button, void functionref( var ) func )
{
	file.clicks[ button ] <- func
}

void function PartyUp_MaybeTextBox( var button )
{
	if ( uiGlobal.activeMenu != null )
		thread PartyUp_MaybeTextBoxThread( uiGlobal.activeMenu, null )
}

void function PartyUp_MouseDown( var button )
{
	if ( uiGlobal.activeMenu != null )
		thread PartyUp_MaybeTextBoxThread( uiGlobal.activeMenu, GetFocus() )
}

void function PartyUp_MaybeTextBoxThread( var menu, var before )
{
	WaitFrame()
	// Into a text box and out of it, the focus only moves once you let go.
	while ( InputIsButtonDown( MOUSE_LEFT ) )
		WaitFrame()
	WaitFrame()
	var now = GetFocus()
	if ( uiGlobal.activeMenu != menu || now == null )
		return
	if ( PartyUp_IsTextBox( now ) )
		PartyUp_KeyboardFor( now )
	else if ( before != null && now in file.clicks && PartyUp_IsTextBox( before ) )
		file.clicks[ now ]( now )
}

// Nothing in a script says what kind of control it is, but the names of text boxes do: the game's,
// Northstar's and ours.
bool function PartyUp_IsTextBox( var control )
{
	string name = Hud_GetHudName( control ).tolower()
	return name.find( "textentry" ) != null || name.find( "editbox" ) != null || name.find( "txt" ) == 0 || name == "enterpasswordbox"
		|| ( name.len() > 6 && name.slice( name.len() - 6 ) == "search" )
}

// Steam wants to know where the text box is, so the keyboard doesn't cover it.
void function PartyUp_KeyboardFor( var box )
{
	file.menu = uiGlobal.activeMenu
	PU_Command( "KEYBOARD", Hud_GetAbsX( box ) + " " + Hud_GetAbsY( box ) + " " + Hud_GetWidth( box ) + " " + Hud_GetHeight( box ) )
}

void function PartyUp_KeyboardThink()
{
	if ( file.menu == null || file.menu == uiGlobal.activeMenu )
		return
	file.menu = null
	PU_Command( "KEYBOARD" )
}