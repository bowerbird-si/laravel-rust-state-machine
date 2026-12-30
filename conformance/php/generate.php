<?php
declare(strict_types=1);
require __DIR__.'/vendor/autoload.php';
use Symfony\Component\Workflow\{Workflow,StateMachine,Arc,Definition,Transition,Marking};
use Symfony\Component\Workflow\Metadata\InMemoryMetadataStore;
use Symfony\Component\Workflow\Validator\{WorkflowValidator,StateMachineValidator};
use Symfony\Component\Workflow\Dumper\{GraphvizDumper,StateMachineGraphvizDumper,MermaidDumper,PlantUmlDumper};
use Symfony\Contracts\EventDispatcher\EventDispatcherInterface;

class LogEvents implements EventDispatcherInterface {
    public array $log = [];
    public string $deny = '';
    public function dispatch(object $event, ?string $eventName = null): object {
        $name = $event->getTransition()?->getName();
        if ($eventName === 'workflow.guard' && $name === $this->deny) $event->setBlocked(true, 'denied');
        if ($eventName === 'workflow.transition') $event->setContext($event->getContext()+['via'=>'listener']);
        $this->log[] = [$eventName,$name,(object)$event->getMarking()->getPlaces(),(object)(method_exists($event,'getContext') ? $event->getContext() : [])];
        return $event;
    }
}
function pairs(array $m):array{return array_map(null,array_keys($m),array_values($m));}
function scenario(int $seed): array {
    mt_srand($seed);
    $single = $seed%3===0;
    $places = array_slice(['new','é中','a"b#', "x\ny", "a\nb",'<&>',"it\'s"],0,mt_rand(2,7));
    $initial = array_slice($places,0,$single ? 1 : mt_rand(1,2));
    $arcs = function() use ($single,$places) {
        $pool=$places;
        shuffle($pool);
        return array_map(fn($p)=>new Arc($p,$single ? 1 : mt_rand(1,3)),array_slice($pool,0,$single ? 1 : mt_rand(1,3)));
    };
    $transitions=[]; $tm=new SplObjectStorage(); $spec=[];
    $names=['go','back','hold','始"','#&'];
    for ($i=0,$n=mt_rand(3,8);$i<$n;$i++) {
        $name=$i===0?'go':$names[array_rand($names)];
        $from=$i===0?[new Arc('new',1)]:$arcs();
        $to=$i===1?$from:$arcs();
        $t=new Transition($name,$from,$to);
        $transitions[]=$t;
        $meta=$seed%2 && $i===0?['label'=>"A\nB",'color'=>'red','arrow_color'=>'blue','bg_color'=>'gray']:[];
        $tm[$t]=$meta;
        $spec[]=compact('name','from','to')+['meta'=>pairs($meta)];
    }
    $places[]='unused';
    $pm=['new'=>['description'=>"one\ntwo",'bg_color'=>'#abc','label'=>'A<&"']];
    $wm=['description'=>'plan','version'=>'1'];
    $d=new Definition($places,$transitions,$initial,new InMemoryMetadataStore($wm,$pm,$tm));
    $events=[null,[],['workflow.entered','workflow.transition'],['!workflow.leave']][$seed%4];
    $log=new LogEvents();
    $class=$single?StateMachine::class:Workflow::class;
    $w=new $class($d,null,$log,'net',$events);
    $subject=(object)['marking'=>null];
    $validation=[];
    foreach ([new WorkflowValidator(),new WorkflowValidator(true),new StateMachineValidator()] as $v) {
        try {$v->validate($d,'net');$validation[]='';} catch(Throwable $e){$validation[]=$e->getMessage();}
    }
    $steps=[];
    for ($i=0;$i<6;$i++) {
        $name=$i===0?'go':($i===5?'missing':$names[array_rand($names)]);
        $log->deny=$i===0 && $seed%5===0?'go':$names[array_rand($names)];
        $ctx=['step'=>$i];
        if ($i%2) $ctx['workflow_disable_announce_event']=true;
        $error=''; $codes=[];
        try {$w->apply($subject,$name,$ctx);}catch(Throwable $e){$error=$e->getMessage();
            if(method_exists($e,'getTransitionBlockerList')) foreach($e->getTransitionBlockerList() as $b)$codes[]=$b->getCode();}
        $enabled=array_map(fn($t)=>$t->getName(),$w->getEnabledTransitions($subject));
        $marking=(object)$w->getMarking($subject)->getPlaces();
        $steps[]=compact('name','ctx','error','codes','enabled','marking')+['deny'=>$log->deny,'log'=>$log->log];
        $log->log=[];
    }
    $direction=['LR','RL','TD','TB','BT'][$seed%5];
    $options=['with-metadata'=>true,'label'=>'Flow','title'=>'Demo'];
    $dumps=[];
    foreach ([new GraphvizDumper(),new StateMachineGraphvizDumper(),new MermaidDumper('workflow',$direction),new MermaidDumper('statemachine',$direction),new PlantUmlDumper('square'),new PlantUmlDumper('arrow')] as $dump)
        $dumps[]=$dump->dump($d,new Marking((array)$marking),$options);
    $pm=array_map('pairs',$pm); $wm=pairs($wm);
    return compact('places','initial','spec','pm','wm','single','events','validation','steps','direction','dumps');
}
if (isset($argv[1])) {
    for ($i=1;$i<=(int)$argv[1];$i++) echo json_encode(scenario($i),JSON_THROW_ON_ERROR)."\n";
    exit;
}
$cases=json_decode(file_get_contents(__DIR__.'/../cases/nets.json'),true)['cases'];
foreach ($cases as &$case) $case['out']=scenario($case['seed']);
$generated_by=['generator'=>'conformance/php/generate.php','php'=>PHP_VERSION,'packages'=>array_column(json_decode(file_get_contents(__DIR__.'/vendor/composer/installed.json'),true)['packages'],'version','name')];
file_put_contents(__DIR__.'/../fixtures/nets.json',json_encode(compact('generated_by','cases'),JSON_THROW_ON_ERROR|JSON_UNESCAPED_UNICODE|JSON_UNESCAPED_SLASHES)."\n");
