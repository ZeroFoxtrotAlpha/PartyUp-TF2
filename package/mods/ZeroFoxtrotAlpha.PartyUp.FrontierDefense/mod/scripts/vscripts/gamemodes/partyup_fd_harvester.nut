// PartyUp's Frontier Defense: the Harvester.
//
// A new one stands there at the start of every round. Only enemies hurt it, its shield comes back
// after a quiet moment, and a pilot can bring it a Titan's battery.

global function PUFD_HarvesterInit
global function PUFD_HarvesterBuild
global function PUFD_HarvesterStart
global function PUFD_Harvester
global function PUFD_HarvesterGuard
global function PUFD_HarvesterRefill
global function PUFD_HarvesterBoost
global function PUFD_HarvesterHurtSince
global function PUFD_HarvesterMark
global function PUFD_HarvesterUnhurt
global function PUFD_HarvesterKillers
global function PUFD_SetLostCallback
global function PUFD_SetHelpedCallback

struct
{
	entity harvester
	entity hull
	entity rings
	entity beam
	entity shield

	float lastDamage = -999.0
	float guardedUntil = -999.0 // nothing hurts it before this
	bool guarded = true // between waves
	bool shieldDown = false
	float damageTaken = 0.0
	float marked = 0.0
	table<int, float> damageBy // which kind of enemy did how much, since the wave began
	int damageWarned = 100

	void functionref() lost
	void functionref( entity, bool ) helped
} file

const float SHIELD_BOOST_TIME = 5.0
const float BATTERY_SHIELD = 1.0 // of the full shield
const float BATTERY_HEALTH = 0.08 // of the full health

// What the big hits count for. Titans' cores and ejections are meant for other Titans.
const float DAMAGE_CORE = 0.6
const float DAMAGE_NUKE = 0.45
const float DAMAGE_BURN = 0.5
const float DAMAGE_ROCKET = 0.35

void function PUFD_HarvesterInit()
{
	RegisterSignal( "PUFD_HarvesterGone" )
	AddClientCommandCallback( "FD_UseHarvesterShieldBoost", ClientCommand_UseShieldBoost )
}

void function PUFD_SetLostCallback( void functionref() func )
{
	file.lost = func
}

void function PUFD_SetHelpedCallback( void functionref( entity, bool ) func )
{
	file.helped = func
}

entity function PUFD_Harvester()
{
	return file.harvester
}

void function RemoveOld()
{
	foreach ( entity part in [ file.beam, file.shield, file.rings, file.hull, file.harvester ] )
	{
		if ( IsValid( part ) )
			part.Destroy()
	}
}

void function PUFD_HarvesterBuild()
{
	RemoveOld()

	int health = GetCurrentPlaylistVarInt( "fd_harvester_health", 25000 )
	int shield = GetCurrentPlaylistVarInt( "fd_harvester_shield", 6000 )
	vector origin = PUFD_HarvesterOrigin()
	vector angles = PUFD_HarvesterAngles()

	entity harvester = CreateEntity( "prop_script" )
	harvester.SetValueForModelKey( MODEL_HARVESTER_TOWER )
	harvester.SetOrigin( origin )
	harvester.SetAngles( angles )
	harvester.kv.solid = SOLID_VPHYSICS
	harvester.SetMaxHealth( health )
	harvester.SetHealth( health )
	harvester.SetShieldHealthMax( shield )
	harvester.SetShieldHealth( shield )
	SetTeam( harvester, TEAM_MILITIA )
	DispatchSpawn( harvester )

	harvester.SetArmorType( ARMOR_TYPE_HEAVY )
	harvester.EnableAttackableByAI( 30, 0, AI_AP_FLAG_NONE )
	SetObjectCanBeMeleed( harvester, true )
	SetVisibleEntitiesInConeQueriableEnabled( harvester, true )
	harvester.Minimap_SetAlignUpright( true )
	harvester.Minimap_AlwaysShow( TEAM_IMC, null )
	harvester.Minimap_AlwaysShow( TEAM_MILITIA, null )
	harvester.Minimap_SetHeightTracking( true )
	harvester.Minimap_SetZOrder( MINIMAP_Z_OBJECT )
	harvester.Minimap_SetCustomState( eMinimapObject_prop_script.FD_HARVESTER )
	AddEntityCallback_OnFinalDamaged( harvester, OnHurt )
	AddEntityCallback_OnPostDamaged( harvester, OnHurtDone )
	file.harvester = harvester

	// The model itself is only what you see. This is what you bump into.
	entity hull = CreatePropDynamic( MODEL_HARVESTER_TOWER_COLLISION, origin, angles, 0 )
	hull.Hide()
	hull.Solid()
	file.hull = hull

	file.rings = CreatePropDynamic( MODEL_HARVESTER_TOWER_RINGS, origin, angles, 6 )
	thread PlayAnim( file.rings, "generator_cycle_fast" )

	file.guarded = true
	file.guardedUntil = -999.0
	file.shieldDown = false
	file.damageTaken = 0.0
	file.marked = 0.0
	file.damageWarned = 100
	file.damageBy = {}

	SetGlobalNetEnt( "FD_activeHarvester", harvester )
	SetGlobalNetTime( "FD_harvesterInvulTime", 0.0 )
}

void function PUFD_HarvesterStart()
{
	if ( !IsAlive( file.harvester ) )
		return
	thread HarvesterThink( file.harvester )
	thread HarvesterAlarm( file.harvester )
	thread HarvesterTakesBatteries( file.harvester )
}

// Between waves nothing can hurt it.
void function PUFD_HarvesterGuard( bool on )
{
	file.guarded = on
}

// A finished wave gives it back what it lost.
void function PUFD_HarvesterRefill()
{
	if ( !IsAlive( file.harvester ) )
		return
	if ( file.harvester.GetHealth() < file.harvester.GetMaxHealth() )
		PlayFactionDialogueToTeam( "fd_baseHealthRecharge", TEAM_MILITIA )
	file.harvester.SetHealth( file.harvester.GetMaxHealth() )
	file.lastDamage = -999.0
	file.damageWarned = 100
	file.damageBy = {}
}

void function PUFD_HarvesterMark()
{
	file.marked = file.damageTaken
}

float function PUFD_HarvesterHurtSince()
{
	return file.damageTaken - file.marked
}

bool function PUFD_HarvesterUnhurt()
{
	return IsAlive( file.harvester ) && file.harvester.GetHealth() >= file.harvester.GetMaxHealth()
}

int function MoreDamageFirst( PUFD_Killer a, PUFD_Killer b )
{
	if ( a.share > b.share )
		return -1
	if ( a.share < b.share )
		return 1
	return 0
}

// Who hurt it most since the wave began, for the hint after losing.
array<PUFD_Killer> function PUFD_HarvesterKillers()
{
	array<PUFD_Killer> killers
	float total = 0.0
	foreach ( int id, float amount in file.damageBy )
		total += amount
	if ( total <= 0.0 )
		return killers
	foreach ( int id, float amount in file.damageBy )
	{
		PUFD_Killer killer
		killer.id = id
		killer.share = amount / total
		killers.append( killer )
	}
	killers.sort( MoreDamageFirst )
	return killers
}

bool function Protected()
{
	return file.guarded || Time() < file.guardedUntil
}

void function OnHurt( entity harvester, var damageInfo )
{
	if ( !IsValid( harvester ) )
		return

	entity attacker = DamageInfo_GetAttacker( damageInfo )
	if ( Protected() || !IsValid( attacker ) || attacker.GetTeam() == harvester.GetTeam() || GetGameState() != eGameState.Playing )
	{
		DamageInfo_SetDamage( damageInfo, 0 )
		return
	}

	// Some attacks say they may only hit a thing once. The Harvester isn't a person, so it has to
	// keep count itself.
	entity inflictor = DamageInfo_GetInflictor( damageInfo )
	if ( IsValid( inflictor ) && ( inflictor.e.onlyDamageEntitiesOnce || inflictor.e.onlyDamageEntitiesOncePerTick ) )
	{
		if ( inflictor.e.damagedEntities.contains( harvester ) )
		{
			DamageInfo_SetDamage( damageInfo, 0 )
			return
		}
		inflictor.e.damagedEntities.append( harvester )
	}

	switch ( DamageInfo_GetDamageSourceIdentifier( damageInfo ) )
	{
		case eDamageSourceId.mp_titancore_laser_cannon:
		case eDamageSourceId.mp_titancore_salvo_core:
		case eDamageSourceId.mp_titanweapon_flightcore_rockets:
		case eDamageSourceId.mp_titancore_shift_core:
			DamageInfo_ScaleDamage( damageInfo, DAMAGE_CORE )
			break

		case eDamageSourceId.damagedef_nuclear_core:
			DamageInfo_ScaleDamage( damageInfo, DAMAGE_NUKE )
			break

		case eDamageSourceId.mp_weapon_rocket_launcher:
			DamageInfo_ScaleDamage( damageInfo, DAMAGE_ROCKET )
			break

		case eDamageSourceId.mp_titanweapon_meteor_thermite:
		case eDamageSourceId.mp_titanweapon_flame_wall:
		case eDamageSourceId.mp_titanability_slow_trap:
		case eDamageSourceId.mp_titancore_flame_wave_secondary:
		case eDamageSourceId.mp_titanweapon_heat_shield:
			DamageInfo_ScaleDamage( damageInfo, DAMAGE_BURN )
			break
	}

	float damage = DamageInfo_GetDamage( damageInfo )
	if ( damage <= 0.0 )
		return

	file.lastDamage = Time()
	if ( harvester.GetShieldHealth() > 0 )
		PlayFactionDialogueToTeam( "fd_baseShieldTakingDmg", TEAM_MILITIA )
	if ( !file.shieldDown && harvester.GetShieldHealth() - damage <= 0 )
	{
		file.shieldDown = true
		PlayFactionDialogueToTeam( "fd_baseShieldDown", TEAM_MILITIA )
	}
}

void function OnHurtDone( entity harvester, var damageInfo )
{
	if ( !IsAlive( harvester ) || Protected() )
		return

	float damage = DamageInfo_GetDamage( damageInfo )
	if ( damage <= 0.0 )
		return

	file.damageTaken += damage
	int id = PUFD_KindOf( DamageInfo_GetAttacker( damageInfo ) )
	if ( id >= 0 )
	{
		if ( !( id in file.damageBy ) )
			file.damageBy[ id ] <- 0.0
		file.damageBy[ id ] += damage
	}

	int left = int( max( 0.0, harvester.GetHealth() - damage ) )
	WarnAbout( int( 100.0 * left / harvester.GetMaxHealth() ) )
	if ( left > 0 )
	{
		harvester.SetHealth( left )
		return
	}

	// The engine would take the model away at once, so it stays at 1 and we take it down ourselves.
	DamageInfo_SetDamage( damageInfo, 0 )
	harvester.SetHealth( 1 )
	if ( file.guarded )
		return
	file.guarded = true
	thread HarvesterFalls( harvester )
}

void function WarnAbout( int percent )
{
	string line = ""
	foreach ( int step in [ 75, 50, 25, 10 ] )
	{
		if ( percent <= step && file.damageWarned > step )
		{
			file.damageWarned = step
			line = step == 10 ? "fd_baseLowHealth" : "fd_baseHealth" + step
		}
	}
	if ( line != "" )
		PlayFactionDialogueToTeam( line, TEAM_MILITIA )
}

void function HarvesterFalls( entity harvester )
{
	harvester.Signal( "PUFD_HarvesterGone" )
	StopSoundOnEntity( harvester, "coop_generator_ambient_healthy" )
	StopSoundOnEntity( harvester, "coop_generator_underattack_alarm" )
	EmitSoundAtPosition( TEAM_UNASSIGNED, harvester.GetOrigin(), "coop_generator_destroyed" )
	PlayFactionDialogueToTeam( "fd_baseDeath", TEAM_MILITIA )

	foreach ( entity part in [ file.beam, file.shield, file.rings, file.hull ] )
	{
		if ( IsValid( part ) )
			part.Destroy()
	}

	// A copy falls apart. The real one stays, unseen, until the next one is built: nuke and mortar
	// Titans on their way keep asking where it is.
	entity remains = CreatePropDynamic( MODEL_HARVESTER_TOWER, harvester.GetOrigin(), harvester.GetAngles(), 0 )
	remains.Dissolve( ENTITY_DISSOLVE_CORE, < 0, 0, 0 >, 500 )
	harvester.SetHealth( 0 )
	harvester.Hide()
	harvester.NotSolid()

	if ( file.lost != null )
		file.lost()
}

void function Paint( entity effect, float frac )
{
	if ( IsValid( effect ) )
		EffectSetControlPointVector( effect, 1, GetShieldTriLerpColor( 1.0 - frac ) )
}

entity function Glow( entity harvester, asset effect )
{
	entity glow = StartParticleEffectOnEntity_ReturnEntity( harvester, GetParticleSystemIndex( effect ), FX_PATTACH_ABSORIGIN_FOLLOW, 0 )
	EffectSetControlPointVector( glow, 1, GetShieldTriLerpColor( 0.0 ) )
	glow.DisableHibernation()
	return glow
}

void function HarvesterThink( entity harvester )
{
	harvester.EndSignal( "OnDestroy" )
	harvester.EndSignal( "PUFD_HarvesterGone" )

	EmitSoundOnEntity( harvester, "coop_generator_startup" )
	wait 4.0
	file.beam = Glow( harvester, FX_HARVESTER_BEAM )
	file.shield = Glow( harvester, FX_HARVESTER_OVERSHIELD )
	EmitSoundOnEntity( harvester, "coop_generator_ambient_healthy" )

	float regenDelay = max( 1.0, GetCurrentPlaylistVarFloat( "fd_harvester_regen_delay", 10.0 ) )
	float regenTime = max( 1.0, GetCurrentPlaylistVarFloat( "fd_harvester_regen_time", 10.0 ) )
	float shieldMax = float( harvester.GetShieldHealthMax() )
	float shield = shieldMax
	bool filling = false
	float lastTime = Time()

	while ( true )
	{
		WaitFrame()
		float passed = Time() - lastTime
		lastTime = Time()

		shield = float( harvester.GetShieldHealth() )
		if ( shield < shieldMax && Time() - file.lastDamage >= regenDelay )
		{
			if ( !filling )
			{
				filling = true
				EmitSoundOnEntity( harvester, "coop_generator_shieldrecharge_resume" )
				PlayFactionDialogueToTeam( "fd_baseShieldRecharging", TEAM_MILITIA )
			}
			shield = min( shieldMax, shield + max( 1.0, shieldMax / regenTime * passed ) )
			harvester.SetShieldHealth( shield )
			if ( shield >= shieldMax )
			{
				StopSoundOnEntity( harvester, "coop_generator_shieldrecharge_resume" )
				EmitSoundOnEntity( harvester, "coop_generator_shieldrecharge_end" )
				PlayFactionDialogueToTeam( "fd_baseShieldUp", TEAM_MILITIA )
			}
		}
		else if ( filling )
		{
			filling = false
			StopSoundOnEntity( harvester, "coop_generator_shieldrecharge_resume" )
		}

		if ( shield <= 0.0 )
		{
			if ( IsValid( file.shield ) )
			{
				file.shield.Destroy()
				EmitSoundOnEntity( harvester, "coop_generator_shielddown" )
			}
		}
		else
		{
			if ( !IsValid( file.shield ) )
				file.shield = Glow( harvester, FX_HARVESTER_OVERSHIELD )
			if ( shield > shieldMax * 0.25 )
				file.shieldDown = false
		}

		Paint( file.shield, shield / shieldMax )
		Paint( file.beam, float( harvester.GetHealth() ) / harvester.GetMaxHealth() )
	}
}

void function HarvesterAlarm( entity harvester )
{
	harvester.EndSignal( "OnDestroy" )
	harvester.EndSignal( "PUFD_HarvesterGone" )

	while ( true )
	{
		if ( harvester.GetShieldHealth() == 0 && !Protected() )
			wait max( 0.5, EmitSoundOnEntity( harvester, "coop_generator_underattack_alarm" ) )
		else
			wait 0.25
	}
}

// ---------------------------------------------------------------------------------------------
// What pilots can do for it
// ---------------------------------------------------------------------------------------------

void function HarvesterTakesBatteries( entity harvester )
{
	harvester.EndSignal( "OnDestroy" )
	harvester.EndSignal( "PUFD_HarvesterGone" )

	harvester.SetUsable()
	harvester.SetUsableByGroup( "friendlies pilot" )
	harvester.SetUsePrompts( "Hold %use% to put your battery in the Harvester", "Press %use% to put your battery in the Harvester" )

	while ( true )
	{
		entity player = expect entity( harvester.WaitSignal( "OnPlayerUse" ).player )
		if ( !IsAlive( player ) || !player.IsPlayer() || player.IsTitan() )
			continue
		if ( !PlayerHasBattery( player ) )
		{
			SendHudMessage( player, "Steal a battery from an enemy Titan and bring it here", -1, 0.6, 255, 255, 255, 255, 0.15, 2.5, 0.5 )
			wait 1.0
			continue
		}

		entity battery = Rodeo_TakeBatteryAwayFromPilot( player )
		if ( IsValid( battery ) )
			battery.Destroy()
		harvester.SetShieldHealth( harvester.GetShieldHealthMax() * BATTERY_SHIELD )
		harvester.SetHealth( minint( harvester.GetMaxHealth(), int( harvester.GetHealth() + harvester.GetMaxHealth() * BATTERY_HEALTH ) ) )
		EmitSoundOnEntity( harvester, "coop_generator_shieldrecharge_end" )
		MessageToTeam( TEAM_MILITIA, eEventNotifications.FD_PlayerHealedHarvester, null, player )
		if ( file.helped != null )
			file.helped( player, true )
		wait 0.5
	}
}

bool function ClientCommand_UseShieldBoost( entity player, array<string> args )
{
	if ( !IsAlive( player ) || !IsAlive( file.harvester ) || GetGameState() != eGameState.Playing )
		return true
	int left = player.GetPlayerNetInt( "numHarvesterShieldBoost" )
	if ( left <= 0 || Time() < file.guardedUntil )
		return true
	player.SetPlayerNetInt( "numHarvesterShieldBoost", left - 1 )
	PUFD_HarvesterBoost( player )
	return true
}

void function PUFD_HarvesterBoost( entity player )
{
	if ( !IsAlive( file.harvester ) )
		return
	file.guardedUntil = Time() + SHIELD_BOOST_TIME
	SetGlobalNetTime( "FD_harvesterInvulTime", file.guardedUntil )
	file.harvester.SetShieldHealth( file.harvester.GetShieldHealthMax() )
	EmitSoundOnEntity( file.harvester, "coop_generator_shieldrecharge_end" )
	MessageToTeam( TEAM_MILITIA, eEventNotifications.FD_PlayerBoostedHarvesterShield, null, player )
	if ( file.helped != null )
		file.helped( player, false )
}