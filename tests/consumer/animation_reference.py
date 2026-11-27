import argparse
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

p=argparse.ArgumentParser()
p.add_argument("preview",type=Path)
p.add_argument("out",type=Path)
p.add_argument("--browser")
a=p.parse_args()
with sync_playwright() as play:
    browser=play.chromium.launch(executable_path=a.browser)
    page=browser.new_page(viewport={"width":320,"height":180})
    page.goto(a.preview.resolve().as_uri())
    state=page.evaluate("""async () => {
      const bar=document.querySelector('#bar'), track=document.querySelector('#track');
      const width=()=>bar.getBoundingClientRect().width;
      width();bar.classList.add('open');track.classList.add('intro');width();
      const enter=track.getAnimations()[0];enter.pause();enter.currentTime=50;
      const delayed=track.getBoundingClientRect().x;
      for(const t of bar.getAnimations()){t.pause();t.currentTime=120;}
      const mid=width();bar.classList.add('half');width();
      for(const t of bar.getAnimations())t.finish();
      enter.finish();
      return {delayed,mid,width:width(),x:track.getBoundingClientRect().x};
    }""")
    assert state["delayed"]==0 and 40<state["mid"]<180 and state["width"]==100 and state["x"]==60,state
    page.screenshot(path=a.out/"browser.png")
    (a.out/"browser.json").write_text(json.dumps(state),encoding="utf-8")
    browser.close()
