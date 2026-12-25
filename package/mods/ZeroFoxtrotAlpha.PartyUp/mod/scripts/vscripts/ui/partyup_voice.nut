untyped
// The Voice Chat page: when the party hears you, your microphone's gain and activation threshold
// with a live level under it, how loud the party is, and which devices to use. The switch and the
// sliders change their setting by themselves, like the game's own options. The helper only lists
// devices and measures the microphone while this page asks it to.

global function PartyUp_AddVoiceMenu
global function PartyUp_VoiceMode
global function PartyUp_ToggleMic

const int VOICE_ROWS = 8
const int VOICE_OFF = 0
const int VOICE_PUSH = 1
const int VOICE_ALWAYS = 2
const int VOICE_MUTED = 3
const float VOICE_TICK = 0.05
const float VOICE_KEEP = 1.0

struct DeviceList
{
	string convar
	string key  // in the party status
	string what // for the messages
	array<var> buttons
	array<var> labels
	array<string> ids // what each row picks; "\x01" for the row that shows more
	int page = 0
}

struct
{
	var menu
	var description
	var status
	var testButton
	var meterBack
	var meterGate
	var meterHeard
	var meterQuiet
	table<var, string> help
	table<string, string> shown // label -> its text
	DeviceList mics
	DeviceList speakers
	bool asking = false // the helper is measuring for us
	bool testing = false
} file

void function PartyUp_AddVoiceMenu()
{
	AddMenu( "PartyUpVoiceMenu", $"resource/ui/menus/partyup_voice.menu", PartyUp_InitVoiceMenu )
}

void function PartyUp_InitVoiceMenu()
{
	RegisterSignal( "PartyUpVoiceClosed" )
	file.menu = GetMenu( "PartyUpVoiceMenu" )
	file.description = Hud_GetChild( file.menu, "Description" )
	file.status = Hud_GetChild( file.menu, "LblStatus" )
	file.testButton = Hud_GetChild( file.menu, "BtnTest" )
	file.meterBack = Hud_GetChild( file.menu, "MeterBack" )
	file.meterGate = Hud_GetChild( file.menu, "MeterGate" )
	file.meterHeard = Hud_GetChild( file.menu, "MeterHeard" )
	file.meterQuiet = Hud_GetChild( file.menu, "MeterQuiet" )

	PartyUp_VoiceRow( Hud_GetChild( file.menu, "SwchMode" ), "Party Voice Chat", "Push to Talk: hold your talk key and speak.\nAlways On: the party hears you whenever you're louder than the threshold.\nMuted: you hear them, they don't hear you.\nOff: no party voice chat. The game's own voice chat isn't changed." )
	PartyUp_VoiceRow( Hud_GetChild( file.menu, "BtnKeys" ), "Talk and Mute Keys", "Opens Key Bindings, to set Party Push to Talk and Mute Party Microphone. They're under PartyUp at the bottom of the list, and they work in the menus too." )
	PartyUp_VoiceRow( Hud_GetChild( Hud_GetChild( file.menu, "SldGain" ), "BtnDropButton" ), "Microphone Gain", "How loud the party hears you. Speak normally: the level below should get about two thirds of the way." )
	PartyUp_VoiceRow( Hud_GetChild( Hud_GetChild( file.menu, "SldThreshold" ), "BtnDropButton" ), "Activation Threshold", "Only for Always On: quieter than this isn't sent. Set it a little above your room's noise. The level below turns green when you're loud enough." )
	PartyUp_VoiceRow( file.testButton, "Test Microphone", "Hear yourself the way the party would. They don't hear the test. Use headphones, or it echoes." )
	PartyUp_VoiceRow( Hud_GetChild( Hud_GetChild( file.menu, "SldVolume" ), "BtnDropButton" ), "Party Volume", "How loud the party is for you. This doesn't change the game's own volume." )

	file.mics.convar = "party_voice_input"
	file.mics.key = "mics"
	file.mics.what = "microphone"
	file.speakers.convar = "party_voice_output"
	file.speakers.key = "speakers"
	file.speakers.what = "output"
	for ( int i = 0; i < VOICE_ROWS; i++ )
	{
		var mic = Hud_GetChild( file.menu, "BtnMic" + i )
		file.mics.buttons.append( mic )
		file.mics.labels.append( Hud_GetChild( file.menu, "LblMic" + i ) )
		array<var> micLabels = [ Hud_GetChild( file.menu, "LblMicName" + i ), file.mics.labels[ i ] ]
		PartyUp_AddRow( mic, Hud_GetChild( file.menu, "RowMic" + i ), micLabels )
		file.help[ mic ] <- "The microphone for party voice chat. Windows Default follows the one set in Windows."
		AddButtonEventHandler( mic, UIE_GET_FOCUS, PartyUp_VoiceFocused )
		AddButtonEventHandler( mic, UIE_CLICK, PartyUp_VoiceMicClicked )
		var speaker = Hud_GetChild( file.menu, "BtnOut" + i )
		file.speakers.buttons.append( speaker )
		file.speakers.labels.append( Hud_GetChild( file.menu, "LblOut" + i ) )
		array<var> speakerLabels = [ Hud_GetChild( file.menu, "LblOutName" + i ), file.speakers.labels[ i ] ]
		PartyUp_AddRow( speaker, Hud_GetChild( file.menu, "RowOut" + i ), speakerLabels )
		file.help[ speaker ] <- "Where you hear the party: your headset, for example, while the game plays on your speakers."
		AddButtonEventHandler( speaker, UIE_GET_FOCUS, PartyUp_VoiceFocused )
		AddButtonEventHandler( speaker, UIE_CLICK, PartyUp_VoiceSpeakerClicked )
	}

	AddButtonEventHandler( Hud_GetChild( file.menu, "BtnKeys" ), UIE_CLICK, PartyUp_VoiceKeys )
	AddButtonEventHandler( file.testButton, UIE_CLICK, PartyUp_VoiceTest )
	AddMenuEventHandler( file.menu, eUIEvent.MENU_OPEN, PartyUp_VoiceOpened )
	AddMenuEventHandler( file.menu, eUIEvent.MENU_CLOSE, PartyUp_VoiceClosed )
	AddMenuFooterOption( file.menu, BUTTON_A, "#A_BUTTON_SELECT" )
	AddMenuFooterOption( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
}

void function PartyUp_VoiceRow( var button, string label, string help )
{
	SetButtonRuiText( button, label )
	file.help[ button ] <- help
	AddButtonEventHandler( button, UIE_GET_FOCUS, PartyUp_VoiceFocused )
}

void function PartyUp_VoiceFocused( var button )
{
	Hud_SetText( file.description, file.help[ button ] )
}

void function PartyUp_VoiceOpened()
{
	UI_SetPresentationType( ePresentationType.NO_MODELS )
	file.testing = false
	file.shown = {}
	file.mics.page = 0
	file.speakers.page = 0
	PartyUp_VoiceRender()
	PartyUp_DrawRows()
	thread PartyUp_VoiceLoop()
}

void function PartyUp_VoiceClosed()
{
	Signal( uiGlobal.signalDummy, "PartyUpVoiceClosed" )
	PartyUp_VoiceStopAsking()
	SavePlayerSettings()
}

// The helper also stops by itself when it isn't asked again, so the microphone never stays on.
void function PartyUp_VoiceStopAsking()
{
	if ( file.asking )
		PU_Command( "VOICETEST", "0" )
	file.asking = false
	file.testing = false
}

void function PartyUp_VoiceLoop()
{
	Signal( uiGlobal.signalDummy, "PartyUpVoiceClosed" ) // opened again from a page on top of it
	EndSignal( uiGlobal.signalDummy, "PartyUpVoiceClosed" )
	float left = 0.0
	for ( ;; )
	{
		if ( uiGlobal.activeMenu != file.menu )
		{
			PartyUp_VoiceStopAsking()
			left = 0.0
		}
		else
		{
			if ( left <= 0.0 )
			{
				left = VOICE_KEEP
				file.asking = PU_Command( "VOICETEST", file.testing ? "2" : "1" )
				PartyUp_VoiceRender()
			}
			PartyUp_VoiceMeter()
		}
		left -= VOICE_TICK
		wait VOICE_TICK
	}
}

// ---------------------------------------------------------------- drawing

void function PartyUp_VoiceShow( string label, string text )
{
	if ( label in file.shown && file.shown[ label ] == text )
		return
	file.shown[ label ] <- text
	Hud_SetText( Hud_GetChild( file.menu, label ), text )
}

void function PartyUp_VoiceMeter()
{
	int raw = PU_MicLevel()
	bool heard = raw >= 1000
	int level = minint( heard ? raw - 1000 : raw, 100 )
	int full = Hud_GetWidth( file.meterBack )
	int gate = minint( maxint( int( GetConVarFloat( "party_voice_threshold" ) ), 0 ), 100 )
	Hud_SetWidth( file.meterGate, maxint( full * gate / 100, 1 ) )
	Hud_SetVisible( file.meterHeard, heard && level > 0 )
	Hud_SetVisible( file.meterQuiet, !heard && level > 0 )
	Hud_SetWidth( heard ? file.meterHeard : file.meterQuiet, maxint( full * level / 100, 1 ) )

	PartyUp_VoiceShow( "LblGain", PartyUp_Percent( GetConVarFloat( "party_voice_gain" ) ) )
	PartyUp_VoiceShow( "LblThreshold", gate + "%" )
	PartyUp_VoiceShow( "LblVolume", PartyUp_Percent( GetConVarFloat( "party_voice_volume" ) ) )
}

string function PartyUp_Percent( float share )
{
	return int( share * 100.0 + 0.5 ) + "%"
}

void function PartyUp_VoiceRender()
{
	table st = PartyUp_GetStatus()
	SetButtonRuiText( file.testButton, file.testing ? "Stop the Test" : "Test Microphone" )
	bool micGone = PartyUp_VoiceDevices( st, file.mics )
	bool speakerGone = PartyUp_VoiceDevices( st, file.speakers )

	string status = ""
	string error = expect string( st.voiceError )
	if ( !st.steam )
		status = "Steam isn't connected yet, so there's no voice chat right now."
	else if ( micGone || speakerGone )
		status = "The " + ( micGone ? file.mics.what : file.speakers.what ) + " you picked isn't connected. Until it's back, the Windows default is used."
	else if ( error != "" )
		status = error.slice( 0, 1 ).toupper() + error.slice( 1 ) + "."
	else if ( file.testing )
		status = "Testing: you hear yourself, and the party doesn't."
	else if ( GetConVarInt( "party_voice" ) == VOICE_PUSH && !PartyUp_HasTalkKey() )
		status = "Push to Talk needs a key. Set Party Push to Talk in Key Bindings."
	PartyUp_VoiceShow( "LblStatus", status )
}

// Fills one of the two lists. True if the picked device isn't there.
bool function PartyUp_VoiceDevices( table st, DeviceList list )
{
	array devices = expect array( st[ list.key ] )
	string picked = GetConVarString( list.convar )
	array<string> ids = [ "" ]
	array<string> names = [ "Windows Default" ]
	bool found = picked == "" || devices.len() == 0
	foreach ( entry in devices )
	{
		table device = expect table( entry )
		string id = expect string( device.id )
		ids.append( id )
		names.append( PartyUp_Cut( expect string( device.name ), 58 ) )
		found = found || id == picked
	}

	// More than fit: the last row turns the page.
	bool paged = ids.len() > VOICE_ROWS
	int rows = paged ? VOICE_ROWS - 1 : VOICE_ROWS
	int pages = ( ids.len() + rows - 1 ) / rows
	list.page = list.page % pages
	list.ids = []
	for ( int i = 0; i < VOICE_ROWS; i++ )
	{
		int at = list.page * rows + i
		bool more = paged && i == rows
		bool used = more || at < ids.len()
		if ( !used )
		{
			PartyUp_ShowRow( list.buttons[ i ], false )
			continue
		}
		list.ids.append( more ? "\x01" : ids[ at ] )
		PartyUp_ShowRow( list.buttons[ i ], true, more ? "More Devices" : names[ at ] )
		bool inUse = !more && ( found ? ids[ at ] == picked : ids[ at ] == "" )
		Hud_SetText( list.labels[ i ], more ? ( list.page + 1 ) + "/" + pages : ( inUse ? "In Use" : "" ) )
	}
	return !found
}

// ---------------------------------------------------------------- input

void function PartyUp_VoiceMicClicked( var button )
{
	PartyUp_VoicePick( file.mics, int( Hud_GetScriptID( button ) ) )
}

void function PartyUp_VoiceSpeakerClicked( var button )
{
	PartyUp_VoicePick( file.speakers, int( Hud_GetScriptID( button ) ) )
}

void function PartyUp_VoicePick( DeviceList list, int row )
{
	if ( row >= list.ids.len() )
		return
	if ( list.ids[ row ] == "\x01" )
		list.page++
	else
		SetConVarString( list.convar, list.ids[ row ] )
	PartyUp_VoiceRender()
}

void function PartyUp_VoiceTest( var button )
{
	file.testing = !file.testing
	file.asking = PU_Command( "VOICETEST", file.testing ? "2" : "1" )
	PartyUp_VoiceRender()
}

void function PartyUp_VoiceKeys( var button )
{
	AdvanceMenu( GetMenu( "MouseKeyboardBindingsMenu" ) )
}

// ---------------------------------------------------------------- the mode, for the other pages

string function PartyUp_VoiceMode()
{
	switch ( GetConVarInt( "party_voice" ) )
	{
		case VOICE_OFF:
			return "Off"
		case VOICE_ALWAYS:
			return "Always On"
		case VOICE_MUTED:
			return "Muted"
	}
	return "Push to Talk"
}

// The Mute Party Microphone key. Unmuting goes back to what you had before.
void function PartyUp_ToggleMic()
{
	int mode = GetConVarInt( "party_voice" )
	if ( mode == VOICE_OFF )
	{
		PU_LocalNotice( "Party voice chat is off. Turn it on under Voice Chat on the Party page." )
		return
	}
	SetConVarInt( "party_voice", mode == VOICE_MUTED ? GetConVarInt( "party_voice_last" ) : VOICE_MUTED )
	EmitUISound( "Menu.Accept" )
	PU_LocalNotice( mode == VOICE_MUTED ? "Your microphone is back: " + PartyUp_VoiceMode() + "." : "Your microphone is muted for the party." )
}
