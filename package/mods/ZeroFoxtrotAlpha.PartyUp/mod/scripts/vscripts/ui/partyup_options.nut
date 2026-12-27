untyped
// Two things the game's own settings pages were missing. Video: Borderless in Display Mode. The
// plugin takes the frame off the game's window, and the picture gets the monitor's size. Audio:
// Audio Output, Windows' own choice of speakers for an app, which the helper sets.

global function PartyUp_OptionsInit
global function PartyUp_OptionsThink

const string BORDERLESS = "borderless"
const string DEFAULT_OUTPUT = "default"
const int OUTPUT_LETTERS = 24       // what fits next to the arrows
const float OUTPUT_SETTLE = 0.4     // the sound moves once you stop on a device
const float OUTPUT_ANSWER = 8.0
const float DISPLAY_SETTLE = 1.0

struct
{
	var videoMenu
	var display
	void functionref() videoOpen
	void functionref() videoBack
	void functionref( var ) videoApply
	int displayWas = -1 // the game's own mode when the page opened
	bool loaded = false // the plugin knows that the main menu is there

	var audioMenu
	var output
	void functionref() audioOpen
	table<string, string> outputs // ID -> its full name, for all that are in the list
	string picked = DEFAULT_OUTPUT
	string problem = ""
} file

void function PartyUp_OptionsInit()
{
	if ( PartyUp_IsSeat() || PU_Window() == "" )
		return // no window of its own, or no plugin
	PartyUp_VideoInit()
	PartyUp_AudioInit()
}

// ---------------------------------------------------------------- Video: Display Mode

void function PartyUp_VideoInit()
{
	file.videoMenu = GetMenu( "VideoMenu" )
	file.display = Hud_GetChild( file.videoMenu, "SwchDisplayMode" )
	Hud_DialogList_AddListItem( file.display, Localize( "#PU_OPTIONS_BORDERLESS" ), BORDERLESS )
	AddButtonEventHandler( file.display, UIE_CHANGE, PartyUp_DisplayChanged )
	AddButtonEventHandler( file.display, UIE_GET_FOCUS, PartyUp_DisplayFocused )

	file.videoOpen = uiGlobal.menuData[ file.videoMenu ].openFunc
	uiGlobal.menuData[ file.videoMenu ].openFunc = PartyUp_VideoOpened
	file.videoBack = uiGlobal.menuData[ file.videoMenu ].navBackFunc
	uiGlobal.menuData[ file.videoMenu ].navBackFunc = PartyUp_VideoBack
	foreach ( InputDef option in uiGlobal.menuData[ file.videoMenu ].footerData )
	{
		if ( option.input == BUTTON_X )
		{
			file.videoApply = option.activateFunc
			option.activateFunc = PartyUp_VideoApply
		}
	}

	if ( GetConVarString( "party_display_check" ) != "" )
		thread PartyUp_DisplayCheck()
}

// The game knows its first two modes by their place in the list. To it, Borderless is a window.
string function PartyUp_DisplayPicked()
{
	if ( Hud_GetDialogListSelectionValue( file.display ) == BORDERLESS )
		return BORDERLESS
	return Hud_GetDialogListSelectionIndex( file.display ) == 0 ? "fullscreen" : "windowed"
}

bool function PartyUp_DisplayIsBorderless()
{
	return split( PU_Window(), " " )[ 0 ] == BORDERLESS
}

void function PartyUp_VideoOpened()
{
	file.videoOpen()
	file.displayWas = Hud_GetDialogListSelectionIndex( file.display )
	if ( PartyUp_DisplayIsBorderless() )
	{
		if ( PartyUp_DisplayPicked() == "fullscreen" )
			PU_Window( "fullscreen" ) // changed some other way
		else
			Hud_SetDialogListSelectionValue( file.display, BORDERLESS )
	}
	PartyUp_DisplayRows()
	uiGlobal.videoSettingsChanged = false
	UpdateFooterOptions()
}

void function PartyUp_DisplayChanged( var button )
{
	PartyUp_DisplayRows()
	if ( GetFocus() == file.display )
		PartyUp_DisplayFocused( file.display )
}

// Borderless always has the monitor's own size. The game itself greys these out during a match.
void function PartyUp_DisplayRows()
{
	bool enable = PartyUp_DisplayPicked() != BORDERLESS && !( IsConnected() && !IsSingleplayer() )
	Hud_SetEnabled( Hud_GetChild( file.videoMenu, "SwchAspectRatio" ), enable )
	Hud_SetEnabled( Hud_GetChild( file.videoMenu, "SwchResolution" ), enable )
}

void function PartyUp_DisplayFocused( var button )
{
	if ( PartyUp_DisplayPicked() != BORDERLESS )
	{
		SetElementsTextByClassname( file.videoMenu, "MenuItemDescriptionClass", "#ADVANCED_VIDEO_MENU_DISPLAYMODE_DESC" )
		return
	}
	string text = Localize( "#PU_OPTIONS_FILLS_THE_WHOLE_SCREEN_WITHOUT" )
	array<string> window = split( PU_Window(), " " )
	if ( window.len() > 3 && window[ 3 ] == "1" )
		text += "\n\n" + Localize( "#PU_OPTIONS_WINDOWS_MAKES_EVERYTHING_BIGGER_ON" )
	SetElementsTextByClassname( file.videoMenu, "MenuItemDescriptionClass", text )
}

void function PartyUp_VideoApply( var button )
{
	bool later = PartyUp_DisplayLater()
	string before = PartyUp_DisplayBefore()
	file.videoApply( button )
	PartyUp_DisplayAfter( before, later )
}

// The game's own question about changes you haven't applied.
void function PartyUp_VideoBack()
{
	if ( !uiGlobal.videoSettingsChanged )
	{
		file.videoBack()
		return
	}
	DialogData dialogData
	dialogData.header = "#APPLY_CHANGES"
	AddDialogButton( dialogData, "#APPLY", PartyUp_VideoApplyAndClose )
	AddDialogButton( dialogData, "#DISCARD", CloseActiveMenuNoParms )
	AddDialogFooter( dialogData, "#A_BUTTON_SELECT" )
	AddDialogFooter( dialogData, "#B_BUTTON_DISCARD" )
	OpenDialog( dialogData )
}

void function PartyUp_VideoApplyAndClose()
{
	bool later = PartyUp_DisplayLater()
	string before = PartyUp_DisplayBefore()
	VideoOptions_Apply( file.videoMenu )
	CloseActiveMenu()
	PartyUp_DisplayAfter( before, later )
}

// Borderless needs the monitor's size, and the game only changes sizes in the main menu. True if it
// has to wait for that; then nothing changes now.
bool function PartyUp_DisplayLater()
{
	SetConVarBool( "party_display_wanted", false )
	if ( PartyUp_DisplayPicked() != BORDERLESS || !IsConnected() || PartyUp_DisplaySizeRight() )
		return false
	SetConVarBool( "party_display_wanted", true )
	Hud_SetDialogListSelectionIndex( file.display, file.displayWas == 0 ? 0 : 1 )
	return true
}

bool function PartyUp_DisplaySizeRight()
{
	array<string> window = split( PU_Window(), " " )
	int[2] size = GetScreenSize()
	return window.len() > 2 && window[ 1 ] + "x" + window[ 2 ] == size[ 0 ] + "x" + size[ 1 ]
}

// Right before the game applies its part. Returns the mode we had.
string function PartyUp_DisplayBefore()
{
	string pick = PartyUp_DisplayPicked()
	string before = PartyUp_DisplayIsBorderless() ? BORDERLESS : "game"
	SetConVarString( "party_display_check", before + " " + pick )
	PU_Window( pick )
	return before
}

void function PartyUp_DisplayAfter( string before, bool later )
{
	if ( later )
	{
		DialogData dialogData
		dialogData.header = Localize( "#PU_OPTIONS_BORDERLESS_2" )
		dialogData.message = Localize( "#PU_OPTIONS_IT_USES_YOUR_DESKTOPS_RESOLUTION" )
		AddDialogButton( dialogData, "#OK" )
		OpenDialog( dialogData )
		SetConVarString( "party_display_check", "" )
		return
	}
	if ( PartyUp_DisplayPicked() == BORDERLESS && before != BORDERLESS && !IsConnected() )
	{
		SetConVarString( "party_display_check", "" )
		PartyUp_DisplayMatchMonitor( true )
		return
	}
	thread PartyUp_DisplayCheck()
}

// Gives the picture the monitor's size. The game starts its menus over for a new size; `reopen`
// brings the Video page back.
void function PartyUp_DisplayMatchMonitor( bool reopen )
{
	array<string> window = split( PU_Window(), " " )
	if ( window.len() < 3 )
		return
	SetConVarString( "party_display_tried", window[ 1 ] + "x" + window[ 2 ] )
	ClientCommand( "mat_setvideomode " + window[ 1 ] + " " + window[ 2 ] + " 1; mat_savechanges; uiscript_reset" + ( reopen ? "; uiscript_resolutionchanged 0" : "" ) )
}

// After a change: the game asks whether to keep it, and goes back by itself if you don't. Then the
// window has to go back, too.
void function PartyUp_DisplayCheck()
{
	wait DISPLAY_SETTLE
	array<string> change = split( GetConVarString( "party_display_check" ), " " )
	PartyUp_DisplayFit()
	while ( uiGlobal.activeMenu != null && IsDialog( uiGlobal.activeMenu ) )
		wait 0.2
	wait DISPLAY_SETTLE
	SetConVarString( "party_display_check", "" )
	if ( change.len() < 2 )
		return

	// The game puts its rows back to what's really in use.
	if ( file.displayWas == -1 )
		return // they aren't filled in until the page was open
	bool full = Hud_GetDialogListSelectionIndex( file.display ) == 0
	if ( full != ( change[ 1 ] == "fullscreen" ) )
	{
		PU_Window( full ? "fullscreen" : ( change[ 0 ] == BORDERLESS ? BORDERLESS : "windowed" ) )
		wait DISPLAY_SETTLE
	}
	PartyUp_DisplayFit()
}

void function PartyUp_DisplayFit()
{
	int[2] size = GetScreenSize()
	PU_Window( "fit " + size[ 0 ] + " " + size[ 1 ] )
}

// In the main menu: Borderless that had to wait for it, or one on a monitor with a different size
// than last time.
void function PartyUp_OptionsThink()
{
	if ( IsConnected() || uiGlobal.isLoading || uiGlobal.activeMenu != GetMenu( "MainMenu" ) )
		return
	if ( !file.loaded )
		PU_Window( "loaded" )
	file.loaded = true
	bool wanted = GetConVarBool( "party_display_wanted" )
	array<string> window = split( PU_Window( wanted ? BORDERLESS : "" ), " " )
	if ( window.len() < 3 || window[ 0 ] != BORDERLESS )
		return
	SetConVarBool( "party_display_wanted", false )
	// Once for each size, in case it can't be had.
	if ( wanted || ( !PartyUp_DisplaySizeRight() && window[ 1 ] + "x" + window[ 2 ] != GetConVarString( "party_display_tried" ) ) )
		PartyUp_DisplayMatchMonitor( false )
}

// ---------------------------------------------------------------- Audio: Audio Output

void function PartyUp_AudioInit()
{
	RegisterSignal( "PartyUpOutput" )
	file.audioMenu = GetMenu( "AudioMenu" )
	// Comes from a layout patch.
	if ( !Hud_HasChild( file.audioMenu, "SwchPartyUpOutput" ) )
		return
	file.output = Hud_GetChild( file.audioMenu, "SwchPartyUpOutput" )
	SetButtonRuiText( file.output, Localize( "#PU_OPTIONS_AUDIO_OUTPUT" ) )
	PartyUp_OutputAdd( DEFAULT_OUTPUT, Localize( "#PU_WINDOWS_DEFAULT" ) )
	AddButtonEventHandler( file.output, UIE_CHANGE, PartyUp_OutputChanged )
	AddButtonEventHandler( file.output, UIE_GET_FOCUS, PartyUp_OutputFocused )

	file.audioOpen = uiGlobal.menuData[ file.audioMenu ].openFunc
	uiGlobal.menuData[ file.audioMenu ].openFunc = PartyUp_AudioOpened
}

void function PartyUp_OutputAdd( string id, string name )
{
	if ( id in file.outputs )
		return
	file.outputs[ id ] <- name
	Hud_DialogList_AddListItem( file.output, PartyUp_Cut( name, OUTPUT_LETTERS ), id )
}

void function PartyUp_AudioOpened()
{
	file.audioOpen()
	thread PartyUp_OutputAsk( "OUTPUTS", "" )
}

void function PartyUp_OutputChanged( var button )
{
	string id = Hud_GetDialogListSelectionValue( file.output )
	if ( id == file.picked )
		return
	file.picked = id
	file.problem = ""
	PartyUp_OutputFocused( file.output )
	thread PartyUp_OutputAsk( "OUTPUT", id == DEFAULT_OUTPUT ? "" : id )
}

// Asks the helper for the devices, or to change to one, and shows what came of it.
void function PartyUp_OutputAsk( string command, string id )
{
	Signal( uiGlobal.signalDummy, "PartyUpOutput" )
	EndSignal( uiGlobal.signalDummy, "PartyUpOutput" )
	if ( command == "OUTPUT" )
		wait OUTPUT_SETTLE
	var runs = PartyUp_GetStatus().outputRuns
	float until = Time() + OUTPUT_ANSWER
	while ( !PU_Command( command, id ) )
	{
		if ( Time() > until )
		{
			PartyUp_OutputProblem( Localize( "#PU_OPTIONS_PARTYUP_ISNT_CONNECTED_TO_STEAM" ) )
			return
		}
		wait 0.5
	}
	while ( PartyUp_GetStatus().outputRuns == runs )
	{
		if ( Time() > until )
		{
			PartyUp_OutputProblem( Localize( "#PU_OPTIONS_WINDOWS_DIDNT_ANSWER" ) )
			return
		}
		wait 0.1
	}

	table st = PartyUp_GetStatus()
	foreach ( entry in expect array( st.outputs ) )
	{
		table device = expect table( entry )
		PartyUp_OutputAdd( expect string( device.id ), expect string( device.name ) )
	}
	string used = expect string( st.gameOutput )
	if ( used == "" )
		used = DEFAULT_OUTPUT
	else if ( !( used in file.outputs ) )
		PartyUp_OutputAdd( used, Localize( "#PU_OPTIONS_NOT_CONNECTED" ) )
	file.picked = used
	Hud_SetDialogListSelectionValue( file.output, used )
	PartyUp_OutputProblem( expect string( st.outputError ) )
}

void function PartyUp_OutputProblem( string problem )
{
	file.problem = problem
	if ( GetFocus() == file.output )
		PartyUp_OutputFocused( file.output )
}

void function PartyUp_OutputFocused( var button )
{
	string text = file.picked == DEFAULT_OUTPUT ? Localize( "#PU_OPTIONS_WHERE_YOU_HEAR_THE_GAME" ) : Localize( "#PU_OPTIONS_WHERE_YOU_HEAR_THE_GAME_NOW", file.outputs[ file.picked ] )
	text += "\n\n" + Localize( "#PU_OPTIONS_PARTY_VOICE_CHAT_HAS_AN" )
	if ( file.problem != "" )
	{
		string problem = file.problem.find( "." ) == null ? file.problem + "." : file.problem
		text = Localize( "#PU_OPTIONS_IT_CANT_BE_CHANGED_FROM", problem )
	}
	SetElementsTextByClassname( file.audioMenu, "MenuItemDescriptionClass", text )
}
