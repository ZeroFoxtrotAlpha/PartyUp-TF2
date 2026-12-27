untyped
// Party Settings. The switches change their setting by themselves, the way the
// game's own options do; this only labels them and explains the one you're on. The Large Layout has
// room for one group at a time, and a list of the groups on the left.

global function PartyUp_AddSettingsMenu
global function PartyUp_SettingsShow

struct
{
	var menu
	var description
	var nameBox
	var nameButton
	string savedName = ""
	table<var, string> help
	table<var, string> padHelp
	array<var> groups // the list on the left. Only the Large Layout has it
	int group = 0
} file

void function PartyUp_AddSettingsMenu()
{
	PartyUp_AddMenu( "PartyUpSettingsMenu", $"resource/ui/menus/partyup_settings.menu", $"resource/ui/menus/partyup_settings_large.menu", PartyUp_InitSettingsMenu )
}

void function PartyUp_InitSettingsMenu()
{
	file.menu = GetMenu( "PartyUpSettingsMenu" )
	file.description = Hud_GetChild( file.menu, "Description" )
	file.nameBox = Hud_GetChild( file.menu, "TxtName" )
	file.nameButton = Hud_GetChild( file.menu, "BtnName" )
	file.groups = []
	for ( int i = 0; i < PartyUp_CountRows( file.menu, "BtnGroup" ); i++ )
	{
		var button = Hud_GetChild( file.menu, "BtnGroup" + i )
		file.groups.append( button )
		PartyUp_ButtonText( button, PartyUp_SettingsGroupText( i, false ) )
		PartyUp_OnButton( button, UIE_GET_FOCUS, PartyUp_SettingsGroupFocused )
		PartyUp_OnButton( button, UIE_CLICK, PartyUp_SettingsGroupClicked )
	}

	PartyUp_Setting( "SwchFollow", Localize( "#PU_SETTINGS_FOLLOW_LEADER" ), Localize( "#PU_SETTINGS_WHEN_THE_PARTY_LEADER_JOINS" ) )
	PartyUp_Setting( "SwchDelay", Localize( "#PU_SETTINGS_FOLLOW_COUNTDOWN" ), Localize( "#PU_SETTINGS_HOW_LONG_YOU_GET_TO" ) )
	PartyUp_Setting( "SwchWait", Localize( "#PU_SETTINGS_WAIT_WHEN_FULL" ), Localize( "#PU_SETTINGS_IF_THE_LEADERS_SERVER_IS" ) )
	PartyUp_Setting( "SwchAfk", Localize( "#PU_AFK_DETECTION" ), Localize( "#PU_SETTINGS_FIVE_MINUTES_WITHOUT_A_KEY" ) )
	PartyUp_Setting( "SwchHud", Localize( "#PU_SETTINGS_PARTY_HUD" ), Localize( "#PU_SETTINGS_LISTS_YOUR_PARTY_DURING_A" ) )
	PartyUp_Setting( "SwchMarkers", Localize( "#PU_SETTINGS_PARTY_MARKERS" ), Localize( "#PU_SETTINGS_SHOWS_TEAMMATES_FROM_YOUR_PARTY" ),
		Localize( "#PU_SETTINGS_SHOWS_TEAMMATES_FROM_YOUR_PARTY_THROUGH" ) )
	PartyUp_Setting( "BtnSplit", Localize( "#PU_SPLIT_SPLIT_SCREEN" ), Localize( "#PU_SPLIT_ABOUT" ) + PartyUp_SplitNotTested() )
	PartyUp_Setting( "SwchCompact", Localize( "#PU_COMPACT_CHAT" ), Localize( "#PU_SETTINGS_KEEPS_NOTICES_LIKE_THUNDER_IS" ) )
	PartyUp_Setting( "SwchColorblind", Localize( "#PU_COLORBLIND_COLORS" ), Localize( "#PU_SETTINGS_YELLOW_AND_WHITE_FOR_PARTY" ) )
	PartyUp_Setting( "BtnKeys", Localize( "#PU_KEY_BINDINGS" ), Localize( "#PU_SETTINGS_PUSH_TO_TALK_MUTE_QUICK" ) )
	PartyUp_Setting( "SwchDpad", Localize( "#PU_SETTINGS_D_PAD_RIGHT" ), Localize( "#PU_SETTINGS_ON_A_CONTROLLER_IN_A" ) )
	PartyUp_Setting( "SwchLarge", Localize( "#PU_SETTINGS_LARGE_LAYOUT" ), Localize( "#PU_SETTINGS_BIGGER_PAGES_FOR_PARTYUP_FOR" ) )
	PartyUp_Setting( "SwchSounds", Localize( "#PU_SETTINGS_PARTY_SOUNDS" ), Localize( "#PU_SETTINGS_SOUNDS_FOR_INVITES_PARTY_CHAT" ) )
	PartyUp_Setting( "BtnVoice", Localize( "#PU_SETTINGS_VOICE_CHAT" ), Localize( "#PU_SETTINGS_TALK_TO_YOUR_PARTY_ANYWHERE" ) )
	PartyUp_Setting( "SwchPrivate", Localize( "#PU_PRIVATE_PARTY" ), Localize( "#PU_SETTINGS_WHILE_YOU_LEAD_ONLY_PEOPLE" ) )
	PartyUp_Setting( "SwchDnd", Localize( "#PU_SETTINGS_DO_NOT_DISTURB" ), Localize( "#PU_SETTINGS_IGNORES_PARTY_INVITES_OR_LETS" ) )
	PartyUp_Setting( "SwchStreamer", Localize( "#PU_STREAMER_MODE" ), Localize( "#PU_SETTINGS_HIDES_EVERYONE_ELSES_NAMES_ON" ) )
	// Both run outside of Proton.
	string outside = PU_Proton() ? "\n\n" + Localize( "#PU_SETTINGS_ON_LINUX_THE_MANAGER" ) : ""
	PartyUp_Setting( "SwchSong", Localize( "#PU_SETTINGS_SHARE_SPOTIFY_SONG" ), Localize( "#PU_SETTINGS_SHOWS_THE_PARTY_WHAT_YOURE" ) + outside )
	PartyUp_Setting( "SwchDiscord", Localize( "#PU_SETTINGS_DISCORD_STATUS" ), Localize( "#PU_SETTINGS_SHOWS_YOUR_MATCH_AND_YOUR" ) + outside )
	// A narrow button: the other kind of button text shrinks with the button.
	PartyUp_ButtonText( file.nameButton, Localize( "#PU_SETTINGS_SET_NAME" ) )
	string nameHelp = Localize( "#PU_SETTINGS_GIVES_THE_PARTY_A_NAME" )
	file.help[ file.nameButton ] <- nameHelp
	file.help[ file.nameBox ] <- nameHelp
	PartyUp_OnButton( file.nameButton, UIE_GET_FOCUS, PartyUp_SettingFocused )
	PartyUp_OnButton( file.nameBox, UIE_GET_FOCUS, PartyUp_SettingFocused )
	PartyUp_OnButton( file.nameBox, UIE_CHANGE, PartyUp_SettingsNameTyped )

	PartyUp_OnButton( Hud_GetChild( file.menu, "BtnVoice" ), UIE_CLICK, PartyUp_SettingsVoice )
	PartyUp_OnButton( Hud_GetChild( file.menu, "BtnKeys" ), UIE_CLICK, PartyUp_SettingsKeys )
	PartyUp_OnButton( Hud_GetChild( file.menu, "BtnSplit" ), UIE_CLICK, PartyUp_SettingsSplit )
	PartyUp_OnButton( file.nameButton, UIE_CLICK, PartyUp_SettingsName )

	PartyUp_OnMenu( file.menu, eUIEvent.MENU_OPEN, PartyUp_SettingsOpened )
	PartyUp_OnMenu( file.menu, eUIEvent.MENU_CLOSE, PartyUp_SettingsClosed )
	PartyUp_Footer( file.menu, BUTTON_A, "#A_BUTTON_SELECT" )
	PartyUp_Footer( file.menu, BUTTON_B, "#B_BUTTON_BACK", "#BACK" )
	PartyUp_OnInputChange( file.menu, PartyUp_SettingsWords )
}

// padHelp: what it says instead when you're using a controller.
void function PartyUp_Setting( string name, string label, string help, string padHelp = "" )
{
	var button = Hud_GetChild( file.menu, name )
	PartyUp_SettingButton( button, label, help )
	if ( padHelp != "" )
		file.padHelp[ button ] <- padHelp
}

void function PartyUp_SettingButton( var button, string label, string help )
{
	PartyUp_WideText( button, label )
	PartyUp_SwitchTexts( button )
	file.help[ button ] <- help
	PartyUp_OnButton( button, UIE_GET_FOCUS, PartyUp_SettingFocused )
}

void function PartyUp_SettingFocused( var button )
{
	bool pad = button in file.padHelp && IsControllerModeActive()
	Hud_SetText( file.description, pad ? file.padHelp[ button ] : file.help[ button ] )
}

void function PartyUp_SettingsWords()
{
	var focus = GetFocus()
	if ( focus != null && focus in file.help )
		PartyUp_SettingFocused( focus )
}

void function PartyUp_SettingsOpened()
{
	UI_SetPresentationType( ePresentationType.NO_MODELS )
	PartyUp_WideText( Hud_GetChild( file.menu, "BtnVoice" ), Localize( "#PU_VOICE_CHAT_2", PartyUp_VoiceMode() ) )
	file.savedName = expect string( PartyUp_GetStatus().partyName )
	Hud_SetText( file.nameBox, file.savedName )
	PartyUp_ButtonText( file.nameButton, Localize( "#PU_SETTINGS_SET_NAME" ) )
	PartyUp_SettingsDraw()
	// Nobody has to have it, so that's all we say about it.
	string manager = PartyUp_HasManager() ? "" : Localize( "#PU_SETTINGS_THE_FREE_MANAGER" )
	if ( file.groups.len() > 0 )
		Hud_SetText( file.description, PartyUp_SettingsGroupText( file.group, true ) + ( manager == "" ? "" : "\n\n" + manager ) )
	else
		Hud_SetText( Hud_GetChild( file.menu, "LblManager" ), manager )
}

// Only the leader can name the party.
bool function PartyUp_SettingsHas( var item )
{
	table st = PartyUp_GetStatus()
	string name = Hud_GetHudName( item )
	array<string> nameParts = [ "ImgNameHeader", "LblNameHeader", "TxtName", "BtnName", "RowName", "TextName" ]
	if ( nameParts.contains( name ) )
		return st.inParty == true && st.leader == true
	array<string> discordParts = [ "SwchDiscord", "RowDiscord", "TextDiscord" ]
	if ( name == "BtnSplit" )
		return PU_CanSplit()
	return !discordParts.contains( name ) || GetConVarString( "party_discord_app" ) != ""
}

void function PartyUp_SettingsDraw()
{
	// The normal layout is one big group.
	for ( int i = 0; i < maxint( file.groups.len(), 1 ); i++ )
	{
		bool here = file.groups.len() == 0 || i == file.group
		foreach ( item in GetElementsByClassname( file.menu, "PartyUpGroup" + i ) )
		{
			bool used = here && PartyUp_SettingsHas( item )
			Hud_SetVisible( item, used )
			Hud_SetEnabled( item, used )
		}
	}
	foreach ( i, button in file.groups )
		PartyUp_ChooseButton( button, i == file.group )
}

// The names of the groups in the Large Layout, or what they're about.
string function PartyUp_SettingsGroupText( int group, bool about )
{
	switch ( group )
	{
		case 0:
			return about ? Localize( "#PU_SETTINGS_WHAT_HAPPENS_WHEN_YOUR_PARTY" ) : Localize( "#PU_SETTINGS_FOLLOWING_THE_LEADER" )
		case 1:
			return about ? Localize( "#PU_SETTINGS_WHAT_YOU_SEE_OF_YOUR" ) : Localize( "#PU_SETTINGS_IN_A_MATCH" )
		case 2:
			return about ? Localize( "#PU_SETTINGS_THE_SIZE_OF_PARTYUPS_PAGES" ) : Localize( "#PU_SETTINGS_CONTROLS" )
		case 3:
			return about ? Localize( "#PU_SETTINGS_THE_SOUNDS_PARTYUP_MAKES_AND" ) : Localize( "#PU_SETTINGS_SOUND_AND_VOICE" )
		case 4:
			return about ? Localize( "#PU_SETTINGS_WHO_CAN_JOIN_YOU_WHO" ) : Localize( "#PU_SETTINGS_PRIVACY" )
		case 5:
			return about ? Localize( "#PU_SETTINGS_WHAT_YOUR_PARTY_AND_YOUR" ) : Localize( "#PU_SETTINGS_SHARING" )
	}
	if ( !about )
		return Localize( "#PU_SETTINGS_PARTY_NAME" )
	table st = PartyUp_GetStatus()
	return st.inParty == true && st.leader == true ? Localize( "#PU_SETTINGS_A_NAME_FOR_YOUR_PARTY" ) : Localize( "#PU_SETTINGS_THE_PARTY_LEADER_CAN_GIVE" )
}

void function PartyUp_SettingsGroup( var button )
{
	file.group = int( Hud_GetScriptID( button ) )
	PartyUp_SettingsDraw()
	Hud_SetText( file.description, PartyUp_SettingsGroupText( file.group, true ) )
}

// In the Large Layout: the group that this setting is in.
void function PartyUp_SettingsShow( string name )
{
	foreach ( i, button in file.groups )
	{
		foreach ( item in GetElementsByClassname( file.menu, "PartyUpGroup" + i ) )
		{
			if ( Hud_GetHudName( item ) == name )
				PartyUp_SettingsGroup( button )
		}
	}
}

// A mouse only passes over the others on its way to a switch.
void function PartyUp_SettingsGroupFocused( var button )
{
	if ( IsControllerModeActive() )
		PartyUp_SettingsGroup( button )
}

void function PartyUp_SettingsGroupClicked( var button )
{
	PartyUp_SettingsGroup( button )
}

void function PartyUp_SettingsClosed()
{
	PartyUp_SettingsName( null )
	SavePlayerSettings()
}

void function PartyUp_SettingsVoice( var button )
{
	PartyUp_SettingsName( null )
	AdvanceMenu( GetMenu( "PartyUpVoiceMenu" ) )
}

void function PartyUp_SettingsSplit( var button )
{
	PartyUp_SettingsName( null )
	AdvanceMenu( GetMenu( "PartyUpSplitMenu" ) )
}

void function PartyUp_SettingsKeys( var button )
{
	PartyUp_SettingsName( null ) // coming back fills the box in again
	AdvanceMenu( GetMenu( "MouseKeyboardBindingsMenu" ) )
}

void function PartyUp_SettingsName( var button )
{
	table st = PartyUp_GetStatus()
	string name = strip( Hud_GetUTF8Text( file.nameBox ) )
	if ( st.inParty != true || st.leader != true || name == file.savedName )
		return
	file.savedName = name
	PartyUp_ButtonCommand( "name " + name )
	PartyUp_ButtonText( file.nameButton, Localize( "#PU_SETTINGS_SAVED" ) )
}

void function PartyUp_SettingsNameTyped( var box )
{
	if ( strip( Hud_GetUTF8Text( file.nameBox ) ) != file.savedName )
		PartyUp_ButtonText( file.nameButton, Localize( "#PU_SETTINGS_SET_NAME" ) )
}
