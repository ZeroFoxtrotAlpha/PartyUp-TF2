untyped
// Your party during a match: a short list on the left, markers over teammates, pings, Titanfall
// callouts and highlighted names on the scoreboard. Drawn with the game's own HUD elements.
//
// Nothing here gives an edge over the other team: markers, pings and Titan status are only for
// party members on your own team. For anyone else the list just shows the name.

global function PartyUp_HudInit
global function PartyUp_Announce
global function PartyUp_MarkAim
global function PartyUp_MarkMe

const int HUD_ROWS = 8 // seven others, and a heading
const float HUD_TICK = 0.2
const float SCORE_TICK = 3.0
const float HUD_TOP = 0.30     // of the screen's height, under the minimap
const float HUD_LINE = 0.026
const float MARK_TIME = 6.0
const float MARKER_NEAR = 400.0 // no marker over someone right in front of you

struct HudRow
{
	var rui
	string text = ""
	vector color = <0, 0, 0>
	bool shown = true
}

struct HudMarker
{
	entity player
	var rui
	bool visible = false
}

struct
{
	array<HudRow> rows
	array<HudMarker> markers
	table<string, float> pinged // in-game name -> when their last ping goes away
	var sentNameTo = 0 // the helper that knows our in-game name
	bool titanfall = false // our own Titan is on its way down
	bool hadTitan = false
	string score = ""
	float scoreAt = 0.0
} file

void function PartyUp_HudInit()
{
	if ( IsLobby() )
		return
	RegisterSignal( "PartyUpMark" )
	// Frontier Defense uses this hook for its own scoreboard.
	if ( GameRules_GetGameMode().find( "fd" ) != 0 )
		SetScoreboardUpdateCallback( PartyUp_ScoreboardRow )
	file.scoreAt = Time() + SCORE_TICK // after the menu scripts have said where we are
	thread PartyUp_HudThink()
}

// The game's quick announcement in the middle of the screen, with its own sound.
void function PartyUp_Announce( string title, string subtitle )
{
	entity player = GetLocalClientPlayer()
	if ( !IsValid( player ) || IsLobby() )
		return
	AnnouncementFromClass( player, CreateAnnouncementMessageQuick( player, title, subtitle, SCOREBOARD_PARTY_COLOR ) )
}

void function PartyUp_HudThink()
{
	for ( ;; )
	{
		wait HUD_TICK
		entity player = GetLocalClientPlayer()
		if ( !IsValid( player ) )
			continue

		table st = PartyUp_GetStatus()
		if ( st.steam == true && st.helperId != file.sentNameTo && PU_Command( "IGN", player.GetPlayerName() ) )
			file.sentNameTo = st.helperId
		array<entity> team
		PartyUp_DrawRows( st, player, team )
		PartyUp_DrawMarkers( team )
		PartyUp_WatchTitanfall( st, player )
		PartyUp_ReadEvents( player )
		if ( Time() >= file.scoreAt )
			PartyUp_SendScore( player )
		if ( !IsLobby() && GetGameState() >= eGameState.WinnerDetermined )
			PartyUp_KeepEnding( player )
	}
}

// How the match ended, for the Scoreboard on the post-game page (sh_postgame_data.gnut): players,
// our team, IMC's score, Militia's score.
void function PartyUp_KeepEnding( entity player )
{
	string ending = GetPlayerArray().len() + " " + player.GetTeam() + " " + GameRules_GetTeamScore( TEAM_IMC ) + " " + GameRules_GetTeamScore( TEAM_MILITIA )
	if ( GetConVarString( "party_last_match" ) != ending )
		SetConVarString( "party_last_match", ending )
}

// How the match is going, for Discord.
void function PartyUp_SendScore( entity player )
{
	file.scoreAt = Time() + SCORE_TICK
	string score = ""
	if ( GetGameState() == eGameState.Playing && player.GetTeam() >= TEAM_IMC )
	{
		if ( GameRules_GetGameMode() == FD )
			score = "Wave " + ( GetGlobalNetInt( "FD_currentWave" ) + 1 ) + " of " + GetGlobalNetInt( "FD_totalWaves" )
		else
		{
			int best = 0
			foreach ( entity other in GetPlayerArray() )
			{
				if ( IsValid( other ) && other.GetTeam() != player.GetTeam() )
					best = maxint( best, GameRules_GetTeamScore( other.GetTeam() ) )
			}
			score = "Score " + GameRules_GetTeamScore( player.GetTeam() ) + " to " + best
		}
	}
	if ( score != file.score && PU_Command( "SCORE", score ) )
		file.score = score
}

// A party member in this match, by the in-game name they shared.
entity function PartyUp_PlayerNamed( string name )
{
	if ( name != "" )
	{
		foreach ( entity player in GetPlayerArray() )
		{
			if ( IsValid( player ) && player.GetPlayerName() == name )
				return player
		}
	}
	return null
}

// ---------------------------------------------------------------- the list

// Fills `team` with the party members on our side, for the markers.
void function PartyUp_DrawRows( table st, entity me, array<entity> team )
{
	int used = 0
	bool show = GetConVarBool( "party_hud" ) && !IsWatchingKillReplay() && GetGameState() < eGameState.WinnerDetermined
	foreach ( i, member in expect array( st.members ) )
	{
		if ( member == st.me )
			continue
		string ign = PartyUp_ListText( st, "igns", i )
		entity player = PartyUp_PlayerNamed( ign )
		bool here = IsValid( player )
		bool mate = here && player.GetTeam() == me.GetTeam()
		if ( mate )
			team.append( player )
		if ( !show )
			continue

		string name = GetConVarBool( "party_streamer" ) ? "Pilot " + ( i + 1 ) : PartyUp_ListText( st, "shown", i )
		string status = !here ? "Not Here" : ( mate ? PartyUp_PilotStatus( player ) : "Other Team" )
		if ( ign in file.pinged && Time() < file.pinged[ ign ] )
			status = "Pinged"
		if ( PartyUp_ListFlag( st, "talking", i ) )
			status = "Talking"
		vector color = <0.6, 0.6, 0.6>
		if ( status == "Talking" || status == "Pinged" )
			color = <1.0, 1.0, 1.0>
		else if ( mate && IsAlive( player ) )
			color = SCOREBOARD_PARTY_COLOR
		used++
		PartyUp_SetRow( used, name + "   " + status, color )
	}
	if ( used > 0 )
		PartyUp_SetRow( 0, "PARTY" + PartyUp_MyVoice( st ), <1.0, 1.0, 1.0> )
	for ( int i = used == 0 ? 0 : used + 1; i < file.rows.len(); i++ )
		PartyUp_HideRow( file.rows[ i ] )
}

// Next to the heading: whether the party hears you right now.
string function PartyUp_MyVoice( table st )
{
	if ( GetConVarInt( "party_voice" ) == 3 )
		return "   Your Microphone Is Muted"
	foreach ( i, member in expect array( st.members ) )
	{
		if ( member == st.me && PartyUp_ListFlag( st, "talking", i ) )
			return "   You're Talking"
	}
	return ""
}

string function PartyUp_PilotStatus( entity player )
{
	switch ( GetPilotTitanStatusForPlayer( player ) )
	{
		case ePlayerStatusType.PTS_TYPE_READY:
			return "Titan Ready"
		case ePlayerStatusType.PTS_TYPE_DEAD_READY:
			return "Down, Titan Ready"
		case ePlayerStatusType.PTS_TYPE_PILOT_TITAN:
			return "Titan Out"
		case ePlayerStatusType.PTS_TYPE_EVAC:
			return "Dropship"
		case ePlayerStatusType.PTS_TYPE_ION:
			return "Ion"
		case ePlayerStatusType.PTS_TYPE_SCORCH:
			return "Scorch"
		case ePlayerStatusType.PTS_TYPE_RONIN:
			return "Ronin"
		case ePlayerStatusType.PTS_TYPE_TONE:
			return "Tone"
		case ePlayerStatusType.PTS_TYPE_LEGION:
			return "Legion"
		case ePlayerStatusType.PTS_TYPE_NORTHSTAR:
			return "Northstar"
		case ePlayerStatusType.PTS_TYPE_VANGUARD:
			return "Monarch"
	}
	return IsAlive( player ) ? "Pilot" : "Down"
}

void function PartyUp_SetRow( int index, string text, vector color )
{
	if ( index >= HUD_ROWS )
		return
	while ( file.rows.len() <= index )
	{
		HudRow made
		made.rui = CreateCockpitRui( $"ui/cockpit_console_text_top_left.rpak" )
		RuiSetFloat2( made.rui, "msgPos", <0.0, HUD_TOP + file.rows.len() * HUD_LINE, 0.0> )
		RuiSetFloat( made.rui, "msgFontSize", file.rows.len() == 0 ? 24.0 : 28.0 )
		RuiSetFloat( made.rui, "msgAlpha", 0.85 )
		RuiSetFloat( made.rui, "thicken", 0.0 )
		file.rows.append( made )
	}
	// Only touch what changed.
	HudRow row = file.rows[ index ]
	if ( row.text != text )
		RuiSetString( row.rui, "msgText", text )
	if ( row.color != color )
		RuiSetFloat3( row.rui, "msgColor", color )
	if ( !row.shown )
		RuiSetFloat( row.rui, "msgAlpha", 0.85 )
	row.text = text
	row.color = color
	row.shown = true
}

void function PartyUp_HideRow( HudRow row )
{
	if ( row.shown )
		RuiSetFloat( row.rui, "msgAlpha", 0.0 )
	row.shown = false
}

// ---------------------------------------------------------------- markers

void function PartyUp_DrawMarkers( array<entity> team )
{
	entity view = GetLocalViewPlayer()
	bool on = GetConVarBool( "party_markers" ) && IsValid( view ) && view == GetLocalClientPlayer() && !IsWatchingKillReplay()

	array<HudMarker> keep
	foreach ( HudMarker marker in file.markers )
	{
		if ( IsValid( marker.player ) && team.contains( marker.player ) )
		{
			team.fastremovebyvalue( marker.player )
			keep.append( marker )
		}
		else
		{
			RuiDestroyIfAlive( marker.rui )
		}
	}
	// Whoever is left has no marker yet.
	foreach ( entity player in team )
	{
		HudMarker made
		made.player = player
		made.rui = CreateCockpitRui( $"ui/overhead_icon_generic.rpak", MINIMAP_Z_BASE - 20 )
		RuiSetImage( made.rui, "icon", CallsignIcon_GetSmallImage( PlayerCallsignIcon_GetActive( player ) ) )
		RuiSetBool( made.rui, "isVisible", false )
		RuiSetBool( made.rui, "pinToEdge", false )
		RuiSetFloat2( made.rui, "iconSize", <28, 28, 0> )
		RuiTrackFloat3( made.rui, "pos", player, RUI_TRACK_OVERHEAD_FOLLOW )
		keep.append( made )
	}
	file.markers = keep

	foreach ( HudMarker marker in file.markers )
	{
		entity player = marker.player
		bool visible = on && IsAlive( player ) && !IsCloaked( player ) && Distance( view.GetOrigin(), player.GetOrigin() ) > MARKER_NEAR
		if ( visible != marker.visible )
			RuiSetBool( marker.rui, "isVisible", visible )
		marker.visible = visible
	}
}

// ---------------------------------------------------------------- pings and callouts

// Ping where you're looking.
void function PartyUp_MarkAim()
{
	entity player = GetLocalClientPlayer()
	if ( !IsValid( player ) || !IsAlive( player ) || IsLobby() )
		return
	vector eye = player.EyePosition()
	TraceResults hit = TraceLine( eye, eye + player.GetViewVector() * 30000.0, player, TRACE_MASK_SHOT, TRACE_COLLISION_GROUP_NONE )
	PartyUp_SendMark( "ping", hit.endPos + <0, 0, 24> )
}

// "Need help!": shows the party where you are.
void function PartyUp_MarkMe()
{
	entity player = GetLocalClientPlayer()
	if ( IsValid( player ) && !IsLobby() )
		PartyUp_SendMark( "need", player.GetOrigin() + <0, 0, 80> )
}

void function PartyUp_SendMark( string kind, vector at )
{
	PU_Command( "MARK", kind + " " + GetMapName() + " " + int( at.x ) + " " + int( at.y ) + " " + int( at.z ) )
}

// Calling in a Titan tells the party where it lands.
void function PartyUp_WatchTitanfall( table st, entity player )
{
	bool falling = player.GetHotDropImpactTime() > 0
	if ( falling && !file.titanfall )
		file.hadTitan = false
	file.titanfall = falling || file.titanfall
	if ( !file.titanfall || file.hadTitan )
		return
	entity titan = player.GetPetTitan()
	if ( IsValid( titan ) )
	{
		file.hadTitan = true
		file.titanfall = false
		if ( st.inParty )
			PartyUp_SendMark( "titan", titan.GetOrigin() + <0, 0, 240> )
	}
	else if ( !falling )
	{
		file.titanfall = false
	}
}

void function PartyUp_ReadEvents( entity me )
{
	string line = PU_PollEvent()
	while ( line != "" )
	{
		table event = DecodeJSON( line )
		if ( "kind" in event && event.map == GetMapName() )
			PartyUp_ShowMark( event, me )
		line = PU_PollEvent()
	}
}

void function PartyUp_ShowMark( table event, entity me )
{
	string ign = expect string( event.ign )
	entity from = event.me ? me : PartyUp_PlayerNamed( ign )
	array<string> parts = split( expect string( event.pos ), " " )
	if ( !IsValid( from ) || from.GetTeam() != me.GetTeam() || parts.len() != 3 || !GetConVarBool( "party_markers" ) )
		return
	// Your own Titan already has the game's marker.
	if ( event.me && event.kind == "titan" )
		return

	vector at = < parts[ 0 ].tofloat(), parts[ 1 ].tofloat(), parts[ 2 ].tofloat() >
	file.pinged[ ign ] <- Time() + MARK_TIME
	asset icon = $"rui/hud/titanfall_marker_arrow_ready"
	if ( event.kind == "need" )
		icon = CallsignIcon_GetSmallImage( PlayerCallsignIcon_GetActive( from ) )
	if ( GetConVarBool( "party_sounds" ) )
		EmitSoundOnEntity( me, event.kind == "titan" ? "HUD_ingame_notification_slidein_right" : "ui_callerid_chime_friendly" )
	thread PartyUp_MarkThread( from, at, icon )
}

// One mark per person: a new ping replaces their last one.
void function PartyUp_MarkThread( entity from, vector at, asset icon )
{
	Signal( from, "PartyUpMark" )
	EndSignal( from, "PartyUpMark" )
	EndSignal( from, "OnDestroy" )
	var rui = CreateCockpitRui( $"ui/overhead_icon_generic.rpak", MINIMAP_Z_BASE - 10 )
	OnThreadEnd( function() : ( rui )
	{
		RuiDestroyIfAlive( rui )
	} )
	RuiSetImage( rui, "icon", icon )
	RuiSetBool( rui, "isVisible", true )
	RuiSetBool( rui, "pinToEdge", true )
	RuiSetBool( rui, "showClampArrow", true )
	RuiSetFloat2( rui, "iconSize", <48, 48, 0> )
	RuiSetFloat3( rui, "pos", at )
	wait MARK_TIME
}

// ---------------------------------------------------------------- the scoreboard

// Party members get the color the game had for them.
void function PartyUp_ScoreboardRow( entity player, var rui )
{
	if ( !IsValid( player ) || player == GetLocalClientPlayer() )
		return
	table st = PartyUp_GetStatus()
	if ( !st.inParty )
		return
	string name = player.GetPlayerName()
	foreach ( ign in expect array( st.igns ) )
	{
		if ( ign == name )
		{
			RuiSetFloat3( rui, "textColor", SCOREBOARD_PARTY_COLOR )
			return
		}
	}
}
