// PartyUp's Frontier Defense: what the map gives us.
//
// Respawn left the mode's places in the maps: where the Harvester stands, the routes enemies take to
// it, where mortar Titans kneel and a few barricades. Everything here is read from the map, so a new
// map only needs a wave list (partyup_fd_waves.nut).

global function PUFD_MapInit
global function PUFD_MapHasHarvester
global function PUFD_HarvesterOrigin
global function PUFD_HarvesterAngles
global function PUFD_Routes
global function PUFD_PickRoute
global function PUFD_DropSpot
global function PUFD_MortarSpots
global function PUFD_StandSpot
global function PUFD_ShopSpot

struct RecentDrop
{
	vector origin
	float at
}

struct
{
	entity harvester
	array<entity> nodes
	array<entity> mortars
	array<entity> banks
	array<PUFD_Route> routes
	array<RecentDrop> drops
	int mortarSpots = 0
} file

const float DROP_APART = 230.0 // two things never land closer together than this
const float DROP_REMEMBER = 9.0
const int ROUTE_LONGEST = 64
const int AI_TYPE_MORTAR = 0 // the map's own number for a mortar Titan's place

void function PUFD_MapInit()
{
	AddSpawnCallbackEditorClass( "info_target", "info_fd_harvester", FoundHarvester )
	AddSpawnCallbackEditorClass( "info_target", "info_fd_route_node", FoundNode )
	AddSpawnCallbackEditorClass( "info_target", "info_fd_ai_position", FoundPosition )
	AddSpawnCallbackEditorClass( "info_target", "info_fd_mode_model", FoundModel )
	AddSpawnCallbackEditorClass( "info_target", "info_attrition_bank", FoundBank )
	AddCallback_EntitiesDidLoad( ReadMap )
}

void function FoundHarvester( entity ent )
{
	file.harvester = ent
}

void function FoundNode( entity ent )
{
	file.nodes.append( ent )
}

void function FoundPosition( entity ent )
{
	if ( ent.HasKey( "aiType" ) && int( expect string( ent.kv.aiType ) ) == AI_TYPE_MORTAR )
		file.mortars.append( ent )
}

void function FoundBank( entity ent )
{
	file.banks.append( ent )
}

// Sandbags and containers that only stand there in this mode.
void function FoundModel( entity ent )
{
	asset model = ent.GetValueForModelKey()
	if ( model != $"" )
		CreatePropDynamic( model, ent.GetOrigin(), ent.GetAngles(), SOLID_VPHYSICS )
}

void function ReadMap()
{
	if ( !IsValid( file.harvester ) )
	{
		CodeWarning( "PartyUp: " + GetMapName() + " has no place for a Harvester, so Frontier Defense can't run here" )
		return
	}

	foreach ( entity node in file.nodes )
	{
		if ( !node.HasKey( "route_name" ) || expect string( node.kv.route_name ) == "" )
			continue

		PUFD_Route route
		route.name = expect string( node.kv.route_name )
		entity at = node
		while ( IsValid( at ) && route.points.len() < ROUTE_LONGEST )
		{
			route.points.append( at.GetOrigin() )
			array<entity> next = at.GetLinkEntArray()
			at = next.len() > 0 ? next[ 0 ] : null
		}
		file.routes.append( route )
	}
	print( "PartyUp: Frontier Defense found " + file.routes.len() + " routes on " + GetMapName() )

	// Northstar's mortar Titans ask for a place to kneel, and stop with an error when there's none.
	foreach ( entity spot in file.mortars )
	{
		if ( NavMesh_ClampPointForHullWithExtents( spot.GetOrigin(), HULL_TITAN, < 100, 100, 20 > ) == null )
			continue
		AddStationaryAIPosition( spot.GetOrigin(), eStationaryAIPositionTypes.MORTAR_TITAN )
		file.mortarSpots++
	}
	if ( file.mortarSpots > 0 )
	{
		AddTestTargetPosForStationaryPositionValidation( PUFD_HarvesterOrigin() )
		ValidateAndFinalizePendingStationaryPositions()
	}
}

bool function PUFD_MapHasHarvester()
{
	return IsValid( file.harvester )
}

vector function PUFD_HarvesterOrigin()
{
	return IsValid( file.harvester ) ? file.harvester.GetOrigin() : < 0, 0, 0 >
}

vector function PUFD_HarvesterAngles()
{
	return IsValid( file.harvester ) ? file.harvester.GetAngles() : < 0, 0, 0 >
}

array<PUFD_Route> function PUFD_Routes()
{
	return file.routes
}

int function PUFD_MortarSpots()
{
	return file.mortarSpots
}

// The names say who a route is for: "...InfantryOnly" is too narrow for a Titan. The map's own drone
// loops go round and round in the air and never reach the Harvester, so nobody takes those.
bool function RouteSuits( PUFD_Route route, string who )
{
	string name = route.name.tolower()
	bool narrow = name.find( "infantry" ) != null || name.find( "grunt" ) != null || name.find( "tick" ) != null || name.find( "perch" ) != null
	if ( name.find( "drone" ) != null )
		return false
	return who == "titan" ? !narrow : true
}

// One of the routes with this in its name. When none of those suits, any that does.
PUFD_Route ornull function PUFD_PickRoute( string part, string who )
{
	array<PUFD_Route> named
	array<PUFD_Route> any
	string wanted = part.tolower()
	foreach ( PUFD_Route route in file.routes )
	{
		if ( !RouteSuits( route, who ) )
			continue
		any.append( route )
		if ( wanted != "" && route.name.tolower().find( wanted ) == 0 )
			named.append( route )
	}
	if ( named.len() > 0 )
		return named.getrandom()
	if ( any.len() > 0 )
		return any.getrandom()
	return null
}

bool function OpenSky( vector origin )
{
	TraceResults up = TraceLine( origin + < 0, 0, 60 >, origin + < 0, 0, 6000 >, [], TRACE_MASK_SOLID, TRACE_COLLISION_GROUP_NONE )
	return up.hitSky || up.fraction > 0.99
}

bool function DroppedHereJustNow( vector origin )
{
	for ( int i = file.drops.len() - 1; i >= 0; i-- )
	{
		if ( Time() - file.drops[ i ].at > DROP_REMEMBER )
			file.drops.remove( i )
		else if ( Distance2D( file.drops[ i ].origin, origin ) < DROP_APART )
			return true
	}
	return false
}

// Places on the ground between these distances from here, all the way around. The game's own function
// for this only knows big, open faces of the ground, and finds nothing right next to the Harvester.
array<vector> function SpotsAround( vector center, int hull, int count, float nearest, float farthest )
{
	array<vector> spots
	float turn = RandomFloat( 360.0 )
	for ( int i = 0; i < count; i++ )
	{
		vector around = center + AnglesToForward( < 0, turn + 360.0 * i / count, 0 > ) * RandomFloatRange( nearest, farthest )
		vector ornull ground = NavMesh_ClampPointForHullWithExtents( around, hull, < 90, 90, 250 > )
		if ( ground != null )
			spots.append( expect vector( ground ) )
	}
	return spots
}

// You can walk straight from one to the other. A roof or a rock right next to the route has ground too,
// but no way down.
bool function SameGround( vector from, vector to )
{
	if ( fabs( to.z - from.z ) > 40.0 + Distance2D( from, to ) * 0.2 )
		return false
	return TraceLineSimple( from + < 0, 0, 70 >, to + < 0, 0, 70 >, null ) == 1.0
}

// Room for a pod or a Titan. Some routes begin right at a wall that only enemies bump into, and a pod
// inside it never opens.
bool function HasRoom( vector spot, float space )
{
	for ( int i = 0; i < 8; i++ )
	{
		vector side = AnglesToForward( < 0, 45.0 * i, 0 > ) * space
		TraceResults hit = TraceLine( spot + < 0, 0, 70 >, spot + < 0, 0, 70 > + side, [], TRACE_MASK_NPCSOLID_BRUSHONLY, TRACE_COLLISION_GROUP_NONE )
		if ( hit.startSolid || ( hit.fraction < 0.99 && fabs( hit.surfaceNormal.z ) < 0.6 ) )
			return false
	}
	return true
}

// Somewhere to land near the start of a route: on the same ground, under open sky, with room around it,
// and not on top of something that's landing there already.
vector function PUFD_DropSpot( vector around, int hull )
{
	array<vector> spots = SpotsAround( around, hull, 18, 0.0, 420.0 )
	vector ornull best = null
	foreach ( vector spot in spots )
	{
		if ( !SameGround( around, spot ) || !OpenSky( spot ) || !HasRoom( spot, hull == HULL_TITAN ? 200.0 : 150.0 ) )
			continue
		if ( best == null )
			best = spot
		if ( DroppedHereJustNow( spot ) )
			continue
		best = spot
		break
	}

	vector chosen = around
	if ( best != null )
		chosen = expect vector( best )
	else
	{
		vector ornull ground = NavMesh_ClampPointForHullWithExtents( around, hull, < 300, 300, 200 > )
		if ( ground != null )
			chosen = expect vector( ground )
	}

	RecentDrop drop
	drop.origin = chosen
	drop.at = Time()
	file.drops.append( drop )
	return chosen
}

// Nothing in between, except the Harvester itself.
bool function SeesHarvester( vector spot, entity except )
{
	vector eyes = spot + < 0, 0, 80 >
	vector middle = PUFD_HarvesterOrigin() + < 0, 0, 140 >
	TraceResults sight = TraceLine( eyes, middle, except, TRACE_MASK_SOLID_BRUSHONLY, TRACE_COLLISION_GROUP_NONE )
	return ( 1.0 - sight.fraction ) * Distance( eyes, middle ) < 180.0
}

// Somewhere to stand and shoot at the Harvester from.
vector function PUFD_StandSpot( entity npc, int hull, float nearest, float farthest )
{
	vector center = PUFD_HarvesterOrigin()
	vector best = center
	float bestDist = 99999.0
	foreach ( vector spot in SpotsAround( center, hull, 16, nearest, farthest ) )
	{
		if ( Distance2D( spot, center ) < nearest * 0.8 || ( npc.IsNPC() && !NavMesh_IsPosReachableForAI( npc, spot ) ) )
			continue
		if ( !SeesHarvester( spot, npc ) )
			continue
		float dist = Distance( spot, npc.GetOrigin() )
		if ( dist < bestDist )
		{
			bestDist = dist
			best = spot
		}
	}
	if ( bestDist < 99999.0 )
		return best

	vector ornull ground = NavMesh_ClampPointForHullWithExtents( center, hull, < 500, 500, 200 > )
	return ground == null ? center : expect vector( ground )
}

// The shop stands close to the Harvester, on the side the enemies don't come from.
vector function PUFD_ShopSpot()
{
	vector center = PUFD_HarvesterOrigin()
	foreach ( entity bank in file.banks )
	{
		if ( Distance( bank.GetOrigin(), center ) < 1300 )
			return bank.GetOrigin()
	}

	vector from = < 0, 0, 0 >
	foreach ( PUFD_Route route in file.routes )
	{
		if ( route.points.len() > 1 )
			from += Normalize( route.points[ route.points.len() - 2 ] - center )
	}

	vector best = center
	float bestScore = -99999.0
	foreach ( vector spot in SpotsAround( center, HULL_HUMAN, 32, 380.0, 850.0 ) )
	{
		float score = -1.0 * DotProduct( Normalize( spot - center ), Normalize( from ) )
		score -= fabs( spot.z - center.z ) / 150.0
		if ( !SeesHarvester( spot, null ) )
			score -= 1.0
		if ( score > bestScore )
		{
			bestScore = score
			best = spot
		}
	}
	return best
}