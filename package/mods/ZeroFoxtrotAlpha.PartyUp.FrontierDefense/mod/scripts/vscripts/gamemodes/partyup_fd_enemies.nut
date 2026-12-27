untyped

// PartyUp's Frontier Defense: the enemies.
//
// Every kind lands at the start of a route, follows it to the Harvester and attacks. Nobody may hold
// up a wave: whoever can't get any further tries another way first, and is taken out when that
// doesn't help either.

global function PUFD_EnemiesInit
global function PUFD_FindKind
global function PUFD_KindNames
global function PUFD_Send
global function PUFD_Enemies
global function PUFD_FightersLeft
global function PUFD_StillComing
global function PUFD_KindOf
global function PUFD_ClearEnemies
global function PUFD_TakenOut
global function PUFD_HasReached
global function PUFD_SawFighting
global function PUFD_LastFight

struct
{
	table<string, PUFD_Kind> kinds
	array<string> names
	array<entity> enemies
	table<entity, int> kindOf
	table<entity, bool> reached
	table<string, int> airStarts // by route
	int coming = 0 // sent, but not here yet
	int takenOut = 0
	int round = 0
	float lastFight = 0.0
} file

const int MOST_AT_ONCE = 26 // more than this and even a fast PC gets slow
const float STEP = 0.5
const float NO_PROGRESS = 14.0 // seconds without getting closer before it tries again
const int TRIES_PER_POINT = 2
const int TRIES_IN_ALL = 6
const float NUKE_WAIT = 40.0
const float MORTAR_WAIT = 100.0

void function PUFD_EnemiesInit()
{
	RegisterSignal( "FD_ReachedHarvester" ) // Northstar's nuke Titans wait for this one

	AddInfantry( "grunts", eFD_AITypeIDs.GRUNT, "npc_soldier", "", 260.0, 800.0, 15.0 )
	AddInfantry( "spectres", eFD_AITypeIDs.SPECTRE, "npc_spectre", "", 260.0, 800.0, 22.0 )
	AddInfantry( "stalkers", eFD_AITypeIDs.STALKER, "npc_stalker", "npc_stalker_fd", 170.0, 420.0, 35.0 )
	AddInfantry( "ticks", eFD_AITypeIDs.TICK, "npc_frag_drone", "npc_frag_drone_fd", 120.0, 260.0, 0.0 )

	PUFD_Kind drones = AddKind( "drones", eFD_AITypeIDs.DRONE, "npc_drone", "npc_drone_plasma_fd", "" )
	drones.size = 3
	drones.who = "air"
	drones.hull = HULL_HUMAN
	PUFD_Kind cloak = AddKind( "cloak", eFD_AITypeIDs.DRONE_CLOAK, "npc_drone", "npc_drone_cloaked", "Cloak Drone" )
	cloak.who = "air"
	cloak.hull = HULL_HUMAN

	PUFD_Kind reaper = AddKind( "reaper", eFD_AITypeIDs.REAPER, "npc_super_spectre", "npc_super_spectre_fd", "" )
	reaper.hull = HULL_MEDIUM

	AddTitan( "ion", eFD_AITypeIDs.TITAN, "npc_titan_atlas_stickybomb" )
	AddTitan( "tone", eFD_AITypeIDs.TITAN, "npc_titan_atlas_tracker" )
	AddTitan( "scorch", eFD_AITypeIDs.TITAN, "npc_titan_ogre_meteor" )
	AddTitan( "legion", eFD_AITypeIDs.TITAN, "npc_titan_ogre_minigun" )
	AddTitan( "ronin", eFD_AITypeIDs.TITAN, "npc_titan_stryder_leadwall" )
	AddTitan( "northstar", eFD_AITypeIDs.TITAN, "npc_titan_stryder_sniper" )
	AddTitan( "monarch", eFD_AITypeIDs.TITAN, "npc_titan_atlas_vanguard" )

	PUFD_Kind nuke = AddKind( "nuke", eFD_AITypeIDs.TITAN_NUKE, "npc_titan", "npc_titan_ogre_minigun_nuke", "npc_titan_nuke" )
	nuke.near = 120.0
	nuke.far = 350.0
	PUFD_Kind arc = AddKind( "arc", eFD_AITypeIDs.TITAN_ARC, "npc_titan", "npc_titan_stryder_leadwall_arc", "empTitan" )
	arc.near = 150.0
	arc.far = 330.0
	AddKind( "mortar", eFD_AITypeIDs.TITAN_MORTAR, "npc_titan", "npc_titan_atlas_tracker_mortar", "npc_titan_mortar" )

	AddCallback_OnRoundEndCleanup( PUFD_ClearEnemies )
	AddDamageCallback( "player", OnPlayerHurt )
}

PUFD_Kind function AddKind( string name, int id, string base, string settings, string target )
{
	PUFD_Kind kind
	kind.name = name
	kind.id = id
	kind.base = base
	kind.settings = settings
	kind.target = target
	kind.hull = HULL_TITAN
	file.kinds[ name ] <- kind
	file.names.append( name )
	return kind
}

void function AddInfantry( string name, int id, string base, string settings, float near, float far, float power )
{
	PUFD_Kind kind = AddKind( name, id, base, settings, "" )
	kind.size = 4
	kind.who = "infantry"
	kind.hull = HULL_HUMAN
	kind.near = near
	kind.far = far
	kind.power = power
}

// Two of each: the usual one, and the one with more health that uses its core.
void function AddTitan( string name, int id, string settings )
{
	AddKind( name, id, "npc_titan", settings, settings )
	AddKind( "elite " + name, id, "npc_titan", settings + "_boss_fd", settings + "_boss_fd" )
}

PUFD_Kind function PUFD_FindKind( string name )
{
	return file.kinds[ name ]
}

array<string> function PUFD_KindNames()
{
	return file.names
}

int function PUFD_KindOf( entity ent )
{
	if ( IsValid( ent ) && ent in file.kindOf )
		return file.kindOf[ ent ]
	return -1
}

// Somebody hit somebody: the wave isn't stuck.
void function PUFD_SawFighting()
{
	file.lastFight = Time()
}

float function PUFD_LastFight()
{
	return file.lastFight
}

bool function PUFD_HasReached( entity ent )
{
	return ent in file.reached
}

array<entity> function PUFD_Enemies()
{
	array<entity> alive
	foreach ( entity npc in file.enemies )
	{
		if ( IsAlive( npc ) && npc.GetTeam() == TEAM_IMC )
			alive.append( npc )
	}
	file.enemies = alive
	return alive
}

// Who still has to be beaten. Cloak Drones only hide the others, so a wave doesn't wait for them.
int function PUFD_FightersLeft()
{
	int count = 0
	foreach ( entity npc in PUFD_Enemies() )
	{
		if ( PUFD_KindOf( npc ) != eFD_AITypeIDs.DRONE_CLOAK )
			count++
	}
	return count
}

int function PUFD_StillComing()
{
	return file.coming
}

int function PUFD_TakenOut()
{
	return file.takenOut
}

void function PUFD_ClearEnemies()
{
	file.round++
	file.coming = 0
	foreach ( entity npc in GetNPCArrayOfTeam( TEAM_IMC ) )
	{
		if ( IsAlive( npc ) && npc.GetClassName() != "npc_dropship" )
			npc.Die()
	}
	RemoveLeftoverCloakedDrones()
	file.enemies.clear()
	file.kindOf = {}
	file.reached = {}
}

// The harder it gets, the more every hit counts.
void function OnPlayerHurt( entity player, var damageInfo )
{
	entity attacker = DamageInfo_GetAttacker( damageInfo )
	if ( !IsValid( attacker ) || !attacker.IsNPC() || attacker.GetTeam() != TEAM_IMC )
		return
	PUFD_SawFighting()
	float scale = GetCurrentPlaylistVarFloat( "fd_player_damage_scalar", 1.0 )
	if ( scale != 1.0 )
		DamageInfo_ScaleDamage( damageInfo, scale )
}

// ---------------------------------------------------------------------------------------------
// Coming in
// ---------------------------------------------------------------------------------------------

// Sends one drop of this kind. It counts as coming from this moment, so a wave can't end early.
void function PUFD_Send( string name, string routeName )
{
	PUFD_Kind kind = file.kinds[ name ]
	file.coming += kind.size
	thread Send_Threaded( kind, routeName )
}

void function Send_Threaded( PUFD_Kind kind, string routeName )
{
	int round = file.round
	table<string, int> state = { left = kind.size }

	OnThreadEnd(
		function() : ( kind, state, round )
		{
			// Whoever didn't make it here doesn't have to be waited for.
			for ( ; state.left > 0; state.left-- )
			{
				if ( round != file.round )
					break
				file.coming--
				CountDown( kind.id )
			}
		}
	)
	svGlobal.levelEnt.EndSignal( "RoundEnd" )
	svGlobal.levelEnt.EndSignal( "CleanUpEntitiesForRoundEnd" )

	while ( PUFD_Enemies().len() >= MOST_AT_ONCE || ( kind.name == "mortar" && Alive( kind.id ) >= PUFD_MortarSpots() ) )
	{
		if ( kind.name == "mortar" && PUFD_MortarSpots() == 0 )
			return
		wait 1.0
	}

	PUFD_Route ornull found = PUFD_PickRoute( routeName, kind.who )
	if ( found == null )
		return
	PUFD_Route route = expect PUFD_Route( found )

	if ( kind.base == "npc_titan" )
		waitthread DropTitan( kind, route, state )
	else if ( kind.name == "reaper" )
		waitthread DropReaper( kind, route, state )
	else if ( kind.name == "cloak" )
		CallCloakDrone( kind, route, state )
	else if ( kind.who == "air" )
		waitthread CallDrones( kind, route, state )
	else
		waitthread DropPod( kind, route, state )
}

int function Alive( int id )
{
	int count = 0
	foreach ( entity npc in PUFD_Enemies() )
	{
		if ( PUFD_KindOf( npc ) == id )
			count++
	}
	return count
}

void function CountDown( int id )
{
	string name = FD_GetAINetIndex_byAITypeID( id )
	if ( name != "" )
		SetGlobalNetInt( name, maxint( 0, GetGlobalNetInt( name ) - 1 ) )
	if ( id != eFD_AITypeIDs.DRONE_CLOAK ) // these don't count, see PUFD_FightersLeft
		SetGlobalNetInt( "FD_AICount_Current", maxint( 0, GetGlobalNetInt( "FD_AICount_Current" ) - 1 ) )
}

vector function Facing( PUFD_Route route, vector origin )
{
	vector ahead = route.points.len() > 1 ? route.points[ 1 ] : PUFD_HarvesterOrigin()
	return < 0, VectorToAngles( ahead - origin ).y, 0 >
}

// Everyone who comes in goes through here.
void function Enlist( entity npc, PUFD_Kind kind, table<string, int> state )
{
	state.left--
	file.coming = maxint( 0, file.coming - 1 ) // it's 0 already if the wave was cleared while this one was in the air
	file.enemies.append( npc )
	file.kindOf[ npc ] <- kind.id

	npc.Minimap_AlwaysShow( TEAM_MILITIA, null )
	npc.Minimap_SetHeightTracking( true )
	if ( npc.IsTitan() )
	{
		npc.Minimap_SetCustomState( eMinimapObject_npc_titan.AT_BOUNTY_BOSS )
		npc.Minimap_SetAlignUpright( true )
		npc.Minimap_SetZOrder( MINIMAP_Z_NPC )
	}
	else if ( kind.name != "cloak" )
		npc.Minimap_SetCustomState( eMinimapObject_npc.AI_TDM_AI )

	thread Watch( npc, kind.id, file.round )
}

// Dead, gone, or on our side now because someone hacked it: either way it's one less.
void function Watch( entity npc, int id, int round )
{
	while ( IsAlive( npc ) && npc.GetTeam() == TEAM_IMC )
		wait 0.2
	if ( round == file.round )
		CountDown( id )
}

void function LandingMark( vector origin, float time )
{
	entity mark = StartParticleEffectInWorld_ReturnEntity( GetParticleSystemIndex( $"P_ar_titan_droppoint" ), origin, < 0, 0, 1 > )
	SetTeam( mark, TEAM_IMC )
	EffectSetControlPointVector( mark, 1, ENEMY_COLOR_FX )
	mark.kv.VisibilityFlags = ENTITY_VISIBLE_TO_ENEMY
	mark.DisableHibernation()
	wait time
	if ( IsValid( mark ) )
		EffectStop( mark )
}

void function DropPod( PUFD_Kind kind, PUFD_Route route, table<string, int> state )
{
	vector origin = PUFD_DropSpot( route.points[ 0 ], HULL_HUMAN )
	entity pod = CreateDropPod( origin, < 0, 0, 0 > )
	SetTeam( pod, TEAM_IMC )
	InitFireteamDropPod( pod )
	waitthread LaunchAnimDropPod( pod, "pod_testpath", origin, < 0, RandomInt( 360 ), 0 > )

	string squad = MakeSquadName( TEAM_IMC, UniqueString( "partyup_fd" ) )
	int rockets = kind.name == "grunts" ? GetCurrentPlaylistVarInt( "fd_grunt_at_weapon_users", 0 ) : 0
	int captains = kind.name == "grunts" ? GetCurrentPlaylistVarInt( "fd_grunt_shield_captains", 0 ) : 0
	array<entity> guys
	for ( int i = 0; i < kind.size; i++ )
	{
		entity guy = CreateNPC( kind.base, TEAM_IMC, origin, < 0, 0, 0 > )
		if ( i < captains )
			SetSpawnOption_AISettings( guy, "npc_soldier_shield_captain" )
		else if ( kind.settings != "" )
			SetSpawnOption_AISettings( guy, kind.settings )
		DispatchSpawn( guy )
		SetSquad( guy, squad )
		if ( i >= captains && i < captains + rockets )
			GiveRocketLauncher( guy )
		if ( kind.name == "ticks" )
			guy.ai.fragDroneArmed = true

		guy.SetParent( pod, "ATTACH", true )
		guy.EnableNPCFlag( NPC_ALLOW_INVESTIGATE | NPC_ALLOW_HAND_SIGNALS )
		guy.DisableNPCFlag( NPC_ALLOW_PATROL | NPC_ALLOW_FLEE )
		guy.EnableNPCMoveFlag( NPCMF_PREFER_SPRINT )
		Enlist( guy, kind, state )
		guys.append( guy )
	}
	ActivateFireteamDropPod( pod, guys )

	foreach ( entity guy in guys )
	{
		if ( IsAlive( guy ) )
			thread GoToWork( guy, kind, route )
	}
}

void function GiveRocketLauncher( entity guy )
{
	foreach ( entity weapon in guy.GetMainWeapons() )
		guy.TakeWeapon( weapon.GetWeaponClassName() )
	guy.GiveWeapon( "mp_weapon_rocket_launcher" )
	guy.SetActiveWeaponByName( "mp_weapon_rocket_launcher" )
}

void function DropTitan( PUFD_Kind kind, PUFD_Route route, table<string, int> state )
{
	vector origin = PUFD_DropSpot( route.points[ 0 ], HULL_TITAN )
	thread LandingMark( origin, 5.0 )

	string setFile = expect string( Dev_GetAISettingByKeyField_Global( kind.settings, "npc_titan_player_settings" ) )
	entity titan = CreateNPCTitan( setFile, TEAM_IMC, origin, Facing( route, origin ) )
	SetSpawnOption_AISettings( titan, kind.settings )
	SetSpawnOption_Titanfall( titan )
	SetSpawnOption_Warpfall( titan )
	SetTargetName( titan, kind.target )
	DispatchSpawn( titan )
	if ( !IsAlive( titan ) )
		return
	Enlist( titan, kind, state )

	int health = maxint( 2500, titan.GetMaxHealth() + GetCurrentPlaylistVarInt( "fd_titan_health_adjust", 0 ) )
	titan.SetMaxHealth( health )
	titan.SetHealth( health )
	entity soul = titan.GetTitanSoul()
	if ( IsValid( soul ) )
	{
		soul.SetTitanSoulNetBool( "showOverheadIcon", true )
		if ( GetCurrentPlaylistVarInt( "fd_pro_titan_shields", 0 ) == 0 )
			soul.SetShieldHealth( 0 )
	}

	entity harvester = PUFD_Harvester()
	if ( kind.name == "mortar" )
	{
		thread MortarTitanThink( titan, harvester )
		thread WatchMortar( titan )
		return
	}
	if ( kind.name == "nuke" )
		thread NukeTitanThink( titan, harvester )
	if ( kind.name == "arc" )
	{
		if ( !( "electrocutedPlayers" in titan.s ) )
			titan.s.electrocutedPlayers <- []
		thread EMPTitanThinkConstant( titan )
	}
	thread TitanGoesToWork( titan, kind, route )
}

void function TitanGoesToWork( entity titan, PUFD_Kind kind, PUFD_Route route )
{
	titan.EndSignal( "OnDeath" )
	titan.EndSignal( "OnDestroy" )
	WaitTillHotDropComplete( titan )
	GoToWork( titan, kind, route )
}

void function DropReaper( PUFD_Kind kind, PUFD_Route route, table<string, int> state )
{
	vector origin = PUFD_DropSpot( route.points[ 0 ], HULL_MEDIUM )
	thread LandingMark( origin, 5.9 )
	wait 4.7

	entity reaper = CreateNPCFromAISettings( kind.settings, TEAM_IMC, origin, Facing( route, origin ) )
	SetSpawnOption_Titanfall( reaper )
	SetSpawnOption_Warpfall( reaper )
	DispatchSpawn( reaper )
	if ( !IsAlive( reaper ) )
		return
	Enlist( reaper, kind, state )
	Highlight_SetEnemyHighlight( reaper, "enemy_titan" )
	int health = maxint( 1500, reaper.GetMaxHealth() + GetCurrentPlaylistVarInt( "fd_reaper_health_adjust", 0 ) )
	reaper.SetMaxHealth( health )
	reaper.SetHealth( health )
	thread ReaperGoesToWork( reaper, kind, route )
}

void function ReaperGoesToWork( entity reaper, PUFD_Kind kind, PUFD_Route route )
{
	reaper.EndSignal( "OnDeath" )
	reaper.EndSignal( "OnDestroy" )
	WaitSignalTimeout( reaper, 6.0, "WarpfallComplete" )
	GoToWork( reaper, kind, route )
}

void function CallDrones( PUFD_Kind kind, PUFD_Route route, table<string, int> state )
{
	string squad = MakeSquadName( TEAM_IMC, UniqueString( "partyup_fd" ) )
	for ( int i = 0; i < kind.size; i++ )
	{
		// Up from a place with open sky, and one it can get away from.
		int start = AirStart( route )
		vector next = start + 1 < route.points.len() ? route.points[ start + 1 ] : PUFD_HarvesterOrigin()
		vector origin = route.points[ start ] + < 0, 0, 380 >
		for ( int tried = 0; tried < 5; tried++ )
		{
			vector spot = PUFD_DropSpot( route.points[ start ], HULL_HUMAN ) + < 0, 0, RandomFloatRange( 300, 450 ) >
			if ( AirWay( spot, next ).len() == 0 )
				continue
			origin = spot
			break
		}
		entity drone = CreateNPCFromAISettings( kind.settings, TEAM_IMC, origin, Facing( route, origin ) )
		DispatchSpawn( drone )
		if ( !IsAlive( drone ) )
			continue
		SetSquad( drone, squad )
		Enlist( drone, kind, state )
		EmitSoundOnEntity( drone, "cloakdrone_warp_in" )
		thread GoToWork( drone, kind, route )
		wait 0.4
	}
}

void function CallCloakDrone( PUFD_Kind kind, PUFD_Route route, table<string, int> state )
{
	entity drone = SpawnCloakDrone( TEAM_IMC, route.points[ 0 ], < 0, 0, 0 >, PUFD_HarvesterOrigin() )
	if ( IsAlive( drone ) )
		Enlist( drone, kind, state )
}

// ---------------------------------------------------------------------------------------------
// On the way, and at the Harvester
// ---------------------------------------------------------------------------------------------

void function GoToWork( entity npc, PUFD_Kind kind, PUFD_Route route )
{
	npc.EndSignal( "OnDeath" )
	npc.EndSignal( "OnDestroy" )

	// A pod or a parent still holds them for a moment.
	while ( IsValid( npc.GetParent() ) )
		wait 0.2

	table<string, int> tries = { n = 0 }
	for ( int i = kind.who == "air" ? AirStart( route ) + 1 : 1; i < route.points.len(); i++ )
	{
		bool last = i == route.points.len() - 1
		if ( kind.who == "air" )
			waitthread FlyTo( npc, kind, route.points[ i ], last ? kind.far : 360.0, tries )
		else
			waitthread WalkTo( npc, kind, route.points[ i ], last ? kind.far : 360.0, tries )
		if ( Distance2D( npc.GetOrigin(), route.points[ i ] ) < 400.0 )
			tries.n = 0 // it's doing fine
		if ( Distance2D( npc.GetOrigin(), PUFD_HarvesterOrigin() ) < kind.far )
			break
	}
	// Until it's there. One that can't get there is taken out by these two after a few tries.
	while ( Distance2D( npc.GetOrigin(), PUFD_HarvesterOrigin() ) > kind.far * 1.6 )
	{
		if ( kind.who != "air" )
			waitthread WalkTo( npc, kind, PUFD_HarvesterOrigin(), kind.far, tries )
		else if ( AirWay( npc.GetOrigin(), PUFD_HarvesterOrigin() ).len() > 0 )
			waitthread FlyTo( npc, kind, PUFD_HarvesterOrigin(), kind.far, tries )
		else
		{
			tries.n++
			if ( tries.n >= TRIES_IN_ALL )
				TakeOut( npc, kind, "no way to fly from there" )
		}
		wait STEP
	}

	file.reached[ npc ] <- true
	npc.Signal( "FD_ReachedHarvester" )

	if ( kind.name == "nuke" )
	{
		// Northstar's own script walks it up and sets it off. If it can't get there, it goes off here.
		wait NUKE_WAIT
		if ( IsAlive( npc ) )
			thread AutoTitan_SelfDestruct( npc )
		return
	}
	waitthread AttackHarvester( npc, kind )
}

bool function IsFighting( entity npc )
{
	entity enemy = npc.GetEnemy()
	if ( !IsAlive( enemy ) || enemy == PUFD_Harvester() )
		return false
	return Distance( enemy.GetOrigin(), npc.GetOrigin() ) < 2500 && npc.CanSee( enemy )
}

void function SendTo( entity npc, PUFD_Kind kind, vector goal, float radius )
{
	if ( kind.who == "air" )
		npc.AssaultPoint( goal + < 0, 0, 260 > )
	else
		npc.AssaultPointClamped( goal )
	npc.AssaultSetGoalRadius( max( radius, npc.GetMinGoalRadius() ) )
	npc.AssaultSetGoalHeight( 400 )
	npc.AssaultSetFightRadius( 0 )
}

bool function ClearAir( vector from, vector to )
{
	return TraceHull( from, to, < -48, -48, -32 >, < 48, 48, 48 >, [], TRACE_MASK_NPCSOLID_BRUSHONLY, TRACE_COLLISION_GROUP_NONE ).fraction > 0.99
}

// Flying enemies take the straight way, or go up until they can get over what's in between. Empty if
// there's no such way, like to a point under a roof.
array<vector> function AirWay( vector from, vector goal )
{
	array<vector> way
	array<float> heights = [ 260.0, 500.0, 800.0, 1200.0, 1700.0 ]
	foreach ( height in heights )
	{
		if ( !ClearAir( from, goal + < 0, 0, height > ) )
			continue
		way.append( goal + < 0, 0, height > )
		return way
	}
	foreach ( height in heights )
	{
		float z = max( from.z, goal.z + height )
		if ( !ClearAir( from, < from.x, from.y, z > ) || !ClearAir( < from.x, from.y, z >, < goal.x, goal.y, z > ) )
			continue
		way.append( < from.x, from.y, z > )
		way.append( < goal.x, goal.y, z > )
		return way
	}
	return way
}

// Where on a route flying enemies come in: the first point they can fly on from, all the way to the
// Harvester. Some routes begin behind a gate that only walkers fit through.
int function AirStart( PUFD_Route route )
{
	if ( route.name in file.airStarts )
		return file.airStarts[ route.name ]
	int start = 0
	for ( int i = 0; i < route.points.len(); i++ )
	{
		vector at = route.points[ i ] + < 0, 0, 380 >
		for ( int next = i + 1; next < route.points.len(); next++ )
		{
			array<vector> way = AirWay( at, route.points[ next ] )
			if ( way.len() > 0 )
				at = way[ way.len() - 1 ]
		}
		start = i
		if ( Distance2D( at, PUFD_HarvesterOrigin() ) < 900 || AirWay( at, PUFD_HarvesterOrigin() ).len() > 0 )
			break
	}
	file.airStarts[ route.name ] <- start
	return start
}

void function FlyTo( entity npc, PUFD_Kind kind, vector goal, float radius, table<string, int> tries )
{
	npc.EndSignal( "OnDeath" )
	npc.EndSignal( "OnDestroy" )

	foreach ( spot in AirWay( npc.GetOrigin(), goal ) )
	{
		npc.AssaultPoint( spot )
		npc.AssaultSetGoalRadius( max( 100.0, npc.GetMinGoalRadius() ) )
		npc.AssaultSetGoalHeight( 100 )
		npc.AssaultSetFightRadius( 0 )
		float best = Distance( npc.GetOrigin(), spot )
		float since = Time()
		while ( Distance( npc.GetOrigin(), spot ) > 220 && Distance2D( npc.GetOrigin(), goal ) > radius )
		{
			wait STEP
			float dist = Distance( npc.GetOrigin(), spot )
			if ( dist < best - 80 )
			{
				best = dist
				since = Time()
			}
			if ( Time() - since < ( IsFighting( npc ) ? NO_PROGRESS * 3 : NO_PROGRESS ) )
				continue
			tries.n++
			if ( tries.n >= TRIES_IN_ALL )
				TakeOut( npc, kind, "couldn't get any closer than " + int( Distance2D( npc.GetOrigin(), PUFD_HarvesterOrigin() ) ) + " units" )
			return // another way, from where it is now
		}
	}
}

// Goes there, and comes back when it's there or when it can't get any closer.
void function WalkTo( entity npc, PUFD_Kind kind, vector goal, float radius, table<string, int> tries )
{
	npc.EndSignal( "OnDeath" )
	npc.EndSignal( "OnDestroy" )

	SendTo( npc, kind, goal, radius * 0.5 )
	float best = Distance2D( npc.GetOrigin(), goal )
	float since = Time()
	int triesHere = 0

	while ( true )
	{
		wait STEP
		float dist = Distance2D( npc.GetOrigin(), goal )
		if ( dist <= radius )
			return
		if ( dist < best - 80 || ( IsFighting( npc ) && Time() - since < NO_PROGRESS * 3 ) )
		{
			if ( dist < best - 80 )
			{
				best = dist
				since = Time()
			}
			continue
		}
		// It can see the Harvester from here and stays to shoot at it. It's supposed to come closer.
		if ( kind.who == "infantry" && Time() - since > 2.0 && npc.GetEnemy() == PUFD_Harvester() )
			npc.ClearEnemy()
		if ( Time() - since < NO_PROGRESS )
			continue

		// Not getting closer. Ask again, then try the next point, and in the end give up on it.
		since = Time()
		best = dist
		triesHere++
		tries.n++
		if ( tries.n >= TRIES_IN_ALL )
		{
			TakeOut( npc, kind, "couldn't get any closer than " + int( Distance2D( npc.GetOrigin(), PUFD_HarvesterOrigin() ) ) + " units" )
			return
		}
		if ( tries.n >= TRIES_IN_ALL / 2 )
			waitthread Hop( npc, kind, goal )
		if ( triesHere >= TRIES_PER_POINT )
			return
		vector ornull ground = NavMesh_ClampPointForHullWithExtents( goal, kind.hull, < 250, 250, 200 > )
		SendTo( npc, kind, ground == null || kind.who == "air" ? goal : expect vector( ground ), radius * 0.5 )
	}
}

// Asking again didn't help, so something small is in its way. This puts it on the other side of that.
void function Hop( entity npc, PUFD_Kind kind, vector goal )
{
	npc.EndSignal( "OnDeath" )
	npc.EndSignal( "OnDestroy" )

	vector from = npc.GetOrigin()
	vector ahead = Normalize( < goal.x - from.x, goal.y - from.y, 0 > )
	array<float> steps = [ 160.0, 280.0, 420.0, 600.0 ]
	foreach ( step in steps )
	{
		vector ornull ground = NavMesh_ClampPointForHullWithExtents( from + ahead * step, kind.hull, < 120, 120, 200 > )
		if ( ground == null )
			continue
		vector spot = expect vector( ground )
		if ( Distance2D( spot, from ) < 100.0 )
			continue
		npc.SetOrigin( spot )
		WaitFrame()
		if ( NavMesh_IsPosReachableForAI( npc, PUFD_StandSpot( npc, kind.hull, kind.near, kind.far ) ) )
			return
		npc.SetOrigin( from )
	}
}

// It's stuck behind something. The wave goes on without it.
void function TakeOut( entity npc, PUFD_Kind kind, string why )
{
	file.takenOut++
	vector at = npc.GetOrigin()
	print( "PartyUp: took out a stuck enemy: " + kind.name + " at " + int( at.x ) + " " + int( at.y ) + " " + int( at.z ) + " (" + why + ")" )
	npc.Die()
}

void function AttackHarvester( entity npc, PUFD_Kind kind )
{
	npc.EndSignal( "OnDeath" )
	npc.EndSignal( "OnDestroy" )

	float moveAt = 0.0
	while ( IsAlive( PUFD_Harvester() ) )
	{
		entity harvester = PUFD_Harvester()
		if ( Time() >= moveAt )
		{
			moveAt = Time() + RandomFloatRange( 18.0, 30.0 )
			vector spot = PUFD_StandSpot( npc, kind.hull, kind.near, kind.far )
			SendTo( npc, kind, spot, 120.0 )
		}

		if ( kind.name == "ticks" && Distance( npc.GetOrigin(), harvester.GetOrigin() ) < kind.far + 60 )
		{
			npc.Signal( "SuicideSpectreForceExplode" )
			wait 4.0
			if ( IsAlive( npc ) )
				npc.Die()
			return
		}

		// People who are close come first, then the Harvester.
		entity enemy = npc.GetEnemy()
		bool busy = IsAlive( enemy ) && enemy != harvester && Distance( enemy.GetOrigin(), npc.GetOrigin() ) < 1000 && npc.CanSee( enemy )
		if ( !busy && enemy != harvester )
		{
			npc.SetEnemy( harvester )
			npc.SetEnemyLKP( harvester, harvester.GetOrigin() )
		}
		wait 1.0
		if ( !busy && kind.power > 0.0 )
			ShootAt( npc, kind, harvester )
	}
}

// Rifles do nothing to a Titan's armor, and the Harvester has that armor. So their shots count here.
void function ShootAt( entity npc, PUFD_Kind kind, entity harvester )
{
	if ( !IsAlive( harvester ) || npc.GetEnemy() != harvester || Distance( npc.GetOrigin(), harvester.GetOrigin() ) > kind.far * 1.3 )
		return
	entity weapon = npc.GetActiveWeapon()
	if ( IsValid( weapon ) && weapon.GetWeaponClassName() == "mp_weapon_rocket_launcher" )
		return
	if ( npc.CanSee( harvester ) )
		harvester.TakeDamage( kind.power, npc, npc, { damageSourceId = eDamageSourceId.mp_weapon_rspn101 } )
}

// Mortar Titans find their own place, and Northstar tells them to go there only once. Sometimes one
// doesn't move, so it's told again, helped along, and put there in the end.
void function WatchMortar( entity titan )
{
	titan.EndSignal( "OnDeath" )
	titan.EndSignal( "OnDestroy" )

	WaitTillHotDropComplete( titan )
	float since = Time()
	vector last = titan.GetOrigin()
	int tries = 0
	while ( true )
	{
		wait 2.0
		if ( titan.ai.mortarTarget != null )
		{
			file.reached[ titan ] <- true
			return
		}
		if ( Distance( titan.GetOrigin(), last ) > 100 || IsFighting( titan ) )
		{
			last = titan.GetOrigin()
			since = Time()
		}
		entity spot = titan.ai.carryBarrel // Northstar puts this one where the Titan should kneel
		bool knowsWhere = IsValid( spot ) && Length( spot.GetOrigin() ) > 1.0
		if ( Time() - since < ( knowsWhere && tries < 3 ? NO_PROGRESS : MORTAR_WAIT ) )
			continue
		if ( !knowsWhere || tries == 3 )
		{
			TakeOut( titan, file.kinds[ "mortar" ], "never got to a place to fire from" )
			return
		}
		tries++
		since = Time()
		if ( tries == 2 )
			waitthread Hop( titan, file.kinds[ "mortar" ], spot.GetOrigin() )
		else if ( tries == 3 )
			titan.SetOrigin( spot.GetOrigin() )
		titan.Signal( "OnFinishedAssault" ) // Northstar tells it where to go again
	}
}