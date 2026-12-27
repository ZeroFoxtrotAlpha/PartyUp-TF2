untyped
// PartyUp's Frontier Defense: the private match lobby.
//
// Northstar greys the mode out, because its own isn't finished. Ours is, so whoever hosts can pick it.
// It only runs on the PC that hosts, so in somebody else's lobby it stays the way it is.

global function PartyUp_FrontierDefenseMenuInit
global function PartyUp_FrontierDefensePlayers

struct
{
	void functionref() listOpen // what Northstar does when its list opens
	array<var> opened // the buttons we opened up since the list was last drawn
	void functionref() mapsOpen
	string mapBefore // what was picked when the list of maps opened
	int players = 0
} file

const int MADE_FOR = 4
const array<string> FD_MODES = [ "fd_easy", "fd_normal", "fd_hard", "fd_master", "fd_insane" ]
// Respawn made the mode for these, too. Enemies get stuck there with our waves, so they can't be picked yet.
const array<string> NOT_YET = [ "mp_wargames", "mp_rise", "mp_thaw", "mp_drydock" ]

void function PartyUp_FrontierDefenseMenuInit()
{
	if ( "ModesMenu" in uiGlobal.menus )
	{
		// A menu only has room for one of these, so ours runs Northstar's first.
		file.listOpen = uiGlobal.menuData[ GetMenu( "ModesMenu" ) ].openFunc
		uiGlobal.menuData[ GetMenu( "ModesMenu" ) ].openFunc = OnModesOpen
		foreach ( var panel in GetElementsByClassname( GetMenu( "ModesMenu" ), "ModeSelectorPanel" ) )
		{
			AddEventHandlerToButton( panel, "BtnMode", UIE_GET_FOCUS, OnModeFocus )
			AddEventHandlerToButton( panel, "BtnMode", UIE_CLICK, OnModeClick )
		}
	}
	if ( "MapsMenu" in uiGlobal.menus )
	{
		file.mapsOpen = uiGlobal.menuData[ GetMenu( "MapsMenu" ) ].openFunc
		uiGlobal.menuData[ GetMenu( "MapsMenu" ) ].openFunc = OnMapsOpen
		foreach ( var button in GetElementsByClassname( GetMenu( "MapsMenu" ), "MapGridButtons" ) )
			Hud_AddEventHandler( button, UIE_CLICK, OnMapClick )
	}
	if ( "PrivateLobbyMenu" in uiGlobal.menus && Hud_HasChild( GetMenu( "PrivateLobbyMenu" ), "StartMatchButton" ) )
		Hud_AddEventHandler( Hud_GetChild( GetMenu( "PrivateLobbyMenu" ), "StartMatchButton" ), UIE_CLICK, OnStartMatch )
}

bool function Hosting()
{
	#if PARTYUP_MOD
		return PartyUp_InOwnMatch()
	#else
		return true
	#endif
}

// ---------------------------------------------------------------- picking the mode

void function OnModesOpen()
{
	if ( file.listOpen != null )
		file.listOpen()
	file.opened.clear()
	thread OpenModes()
}

// Northstar locks the buttons again every time it draws the list.
void function OpenModes()
{
	var menu = GetMenu( "ModesMenu" )
	array<var> panels = GetElementsByClassname( menu, "ModeSelectorPanel" )
	WaitFrame()
	while ( uiGlobal.activeMenu == menu )
	{
		if ( Hosting() )
		{
			foreach ( var panel in panels )
			{
				var button = Hud_GetChild( panel, "BtnMode" )
				if ( Hud_IsLocked( button ) && !( GetFocus() == button && !ShowsFrontierDefense() ) )
				{
					Hud_SetLocked( button, false )
					file.opened.append( button )
				}
			}
		}
		WaitFrame()
	}
}

// Every locked mode is one of these today. If Northstar ever locks another, it closes again as soon as
// it's selected, which is always before it's clicked.
void function OnModeFocus( var button )
{
	if ( !file.opened.contains( button ) )
		return
	if ( !ShowsFrontierDefense() )
		Hud_SetLocked( button, true )
	file.opened.removebyvalue( button )
}

bool function ShowsFrontierDefense()
{
	string shown = Hud_GetUTF8Text( Hud_GetChild( GetMenu( "ModesMenu" ), "NextModeName" ) ).tolower()
	foreach ( string mode in FD_MODES )
	{
		string name = GetGameModeDisplayName( mode )
		if ( shown == name.tolower() || shown == Localize( name ).tolower() )
			return true
	}
	return false
}

// Northstar keeps the map that's picked if Respawn's list has it. This one comes after Northstar's own click.
void function OnModeClick( var button )
{
	if ( !Hud_IsLocked( button ) && Hosting() && ShowsFrontierDefense() && NOT_YET.contains( PrivateMatch_GetSelectedMap() ) )
		ClientCommand( "SetCustomMap mp_forwardbase_kodai" )
}

// ---------------------------------------------------------------- picking the map

bool function PicksFrontierDefense()
{
	return Hosting() && FD_MODES.contains( PrivateMatch_GetSelectedMode() )
}

void function OnMapsOpen()
{
	if ( file.mapsOpen != null )
		file.mapsOpen()
	file.mapBefore = PrivateMatch_GetSelectedMap()
	if ( PicksFrontierDefense() )
		thread GreyOutMaps()
}

// Northstar draws the whole list again when somebody scrolls or searches.
void function GreyOutMaps()
{
	var menu = GetMenu( "MapsMenu" )
	array<string> names
	foreach ( string map in NOT_YET )
		names.append( Localize( GetMapDisplayName( map ) ).tolower() )
	array<var> panels = GetElementsByClassname( menu, "MapGridInfo" )
	WaitFrame()
	while ( uiGlobal.activeMenu == menu )
	{
		foreach ( var panel in panels )
		{
			if ( Hud_IsVisible( panel ) && names.contains( Localize( Hud_GetUTF8Text( Hud_GetChild( panel, "MapName" ) ) ).tolower() ) )
				Hud_SetVisible( Hud_GetChild( panel, "MapNameLockedForeground" ), true )
		}
		WaitFrame()
	}
}

// Northstar has asked for the map already and closed the list. So ask for the old one again, and say why.
void function OnMapClick( var button )
{
	if ( PicksFrontierDefense() )
		thread CheckMap()
}

void function CheckMap()
{
	string shown = Localize( Hud_GetUTF8Text( Hud_GetChild( GetMenu( "MapsMenu" ), "NextMapName" ) ) ).tolower()
	WaitFrame()
	foreach ( string map in NOT_YET )
	{
		if ( shown != Localize( GetMapDisplayName( map ) ).tolower() )
			continue
		ClientCommand( "SetCustomMap " + ( NOT_YET.contains( file.mapBefore ) ? "mp_forwardbase_kodai" : file.mapBefore ) )
		SayNotYet()
	}
}

void function SayNotYet()
{
	DialogData dialogData
	dialogData.header = Localize( "#PUFD_MENU_NOT_ON_THIS_MAP_YET" )
	dialogData.message = Localize( "#PUFD_MENU_SO_FAR_YOU_CAN_PLAY" )
	AddDialogButton( dialogData, "#OK" )
	OpenDialog( dialogData )
}

// ---------------------------------------------------------------- more than four

// How many are in the lobby. The menus can't count them, so the lobby's own script does.
void function PartyUp_FrontierDefensePlayers( int players )
{
	file.players = players
}

// Northstar starts its countdown on the same click. With more than four of you it's stopped again, and
// the question comes first.
void function OnStartMatch( var button )
{
	bool wrongMap = NOT_YET.contains( PrivateMatch_GetSelectedMap() ) // a guest may pick one, if you let them
	if ( !PicksFrontierDefense() || ( file.players <= MADE_FOR && !wrongMap ) )
		return
	if ( level.ui.privatematch_starting == ePrivateMatchStartState.STARTING )
		return // this click was to stop it
	ClientCommand( "PrivateMatchLaunch" )
	if ( wrongMap )
	{
		SayNotYet()
		return
	}

	DialogData dialogData
	dialogData.header = Localize( "#PUFD_MENU_THATS_MORE_THAN_FOUR" )
	dialogData.message = Localize( "#PUFD_MENU_FRONTIER_DEFENSE_IS_MADE_FOR", file.players )
	AddDialogButton( dialogData, Localize( "#PUFD_MENU_START_ANYWAY" ), StartAnyway )
	AddDialogButton( dialogData, "#BACK" )
	OpenDialog( dialogData )
}

void function StartAnyway()
{
	ClientCommand( "PrivateMatchLaunch" )
}