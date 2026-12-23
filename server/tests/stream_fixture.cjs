// A connected plop always starts with a snapshot. Keep the same stream alive
// for interaction tests. The network and reconnect suites use real HTTP.
module.exports=function streamFixture(state){
  window.PLOP_API='';
  window.EventSource=class extends EventTarget{
    constructor(){
      super();
      window.events=this;
      this.readyState=0;
      queueMicrotask(()=>{
        if(this.readyState===2)return;
        this.readyState=1;
        this.onopen?.();
        this.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(state)}));
      });
    }
    close(){this.readyState=2}
  };
};
