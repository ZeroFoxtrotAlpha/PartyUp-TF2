untyped
// Capture the Flag on maps without flags, on the PC that hosts the match. Many custom maps only
// have places for pilots to start. Northstar's Capture the Flag then has nothing to look up, and the
// first kill ends the match for everybody. A team without a flag gets one where it starts.

global function PartyUp_FlagsInit

struct
{
	bool missing = false // a team has no flag, and there was nowhere to put one
} file

void function PartyUp_FlagsInit()
{
	if ( !( "teamFlags" in level ) )
		return
	// Asked for on every kill, so there has to be an answer, even if it's "none".
	array<int> teams = [ TEAM_IMC, TEAM_MILITIA ]
	foreach ( team in teams )
	{
		if ( !( team in level.teamFlags ) )
			level.teamFlags[ team ] <- null
	}
	AddCallback_EntitiesDidLoad( PartyUp_PlaceFlags )
	AddCallback_GameStateEnter( eGameState.Playing, PartyUp_TellMissingFlags )
}

void function PartyUp_PlaceFlags()
{
	array<int> teams = [ TEAM_IMC, TEAM_MILITIA ]
	foreach ( team in teams )
	{
		if ( PartyUp_HasFlagSpot( team ) )
			continue
		entity start = PartyUp_TeamStart( team )
		if ( !IsValid( start ) || !PartyUp_AddFlagSpot( team, start ) )
		{
			file.missing = true
			printt( "[Party] This map has no flag for team", team, "and no place for one." )
			continue
		}
		printt( "[Party] This map has no flag for team", team, "so it's where the team starts:", start.GetOrigin() )
	}
}

bool function PartyUp_HasFlagSpot( int team )
{
	foreach ( entity spot in GetEntArrayByClass_Expensive( "info_spawnpoint_flag" ) )
	{
		if ( spot.GetTeam() == team )
			return true
	}
	return false
}

bool function PartyUp_AddFlagSpot( int team, entity start )
{
	entity spot = CreateEntity( "info_spawnpoint_flag" )
	if ( !IsValid( spot ) )
		return false
	spot.SetOrigin( start.GetOrigin() )
	spot.SetAngles( < 0, start.GetAngles().y, 0 > )
	DispatchSpawn( spot )
	if ( !IsValid( spot ) )
		return false
	SetTeam( spot, team )
	return PartyUp_HasFlagSpot( team )
}

// The place in the middle of where a team starts, or null.
entity function PartyUp_TeamStart( int team )
{
	array<string> kinds = [ "info_spawnpoint_human_start", "info_spawnpoint_droppod_start", "info_spawnpoint_titan_start", "info_spawnpoint_dropship_start" ]
	foreach ( kind in kinds )
	{
		array<entity> all
		array<entity> forFlags // not marked as being for other modes
		foreach ( entity start in GetEntArrayByClass_Expensive( kind ) )
		{
			if ( start.GetTeam() != team )
				continue
			all.append( start )
			if ( !start.HasKey( "gamemode_ctf" ) || start.kv.gamemode_ctf != "0" )
				forFlags.append( start )
		}
		if ( all.len() == 0 )
			continue
		array<entity> starts = all
		if ( forFlags.len() > 0 )
			starts = forFlags

		vector middle = < 0, 0, 0 >
		foreach ( entity start in starts )
			middle += start.GetOrigin() * ( 1.0 / starts.len() )
		entity best = starts[ 0 ]
		foreach ( entity start in starts )
		{
			if ( Distance( start.GetOrigin(), middle ) < Distance( best.GetOrigin(), middle ) )
				best = start
		}
		return best
	}
	return null
}

void function PartyUp_TellMissingFlags()
{
	if ( !file.missing )
		return
	file.missing = false // once, not again after halftime
	Chat_ServerBroadcast( "This map isn't made for Capture the Flag: it has no flags, so nobody can score." )
}
