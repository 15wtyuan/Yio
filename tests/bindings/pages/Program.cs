using System;
using System.Collections.Generic;
using Yio;

var page = new Container(null, 1);
var owner = new Element(page);
var button = new Button(null, 2);
var target = new Element(button);
owner.Child = button;
if (!ReferenceEquals(page.Get<Button>("button"), button) || page.TryGet<TextElement>("button", out _))
    throw new Exception("Scoped lookup lost type or identity");
if (page.Query<Button>()[0] != button || page.Query("button")[0].Id != "button" || page.Query<TextElement>().Count != 0)
    throw new Exception("Scoped queries lost identity or type");

int count = 0;
void Click() => count++;
button.Clicked += Click;
button.Clicked += Click;
target.Click();
button.Clicked -= Click;
button.Clicked -= Click;
target.Click();
if (count != 1 || target.Subscriptions != 1) throw new Exception("Duplicate subscription or missed removal");
button.Classes.Toggle("wide");
button.Classes.Replace("wide", "tall");
if (button.Classes.Contains("wide") || !button.Classes.Contains("tall")) throw new Exception("Class replacement");
button.Clicked += Click;
page.Dispose();
page.Dispose();
target.Click();
if (!page.IsDisposed || !button.IsDisposed || count != 1) throw new Exception("Retired callback");
try { page.Get<Button>("button"); }
catch (ObjectDisposedException) { Console.WriteLine("YIO_PAGE_BINDINGS_OK"); return; }
throw new Exception("Disposed page allowed lookup");

sealed class Element : IPageElement
{
    readonly Node node;
    readonly HashSet<string> classes = new();
    Action clicked;
    public Node Child;
    public int Subscriptions;
    public Element(Node node) { this.node = node; node.AttachPageElement(this); }
    public string Id => node is Button ? "button" : "";
    public Node Find(string id) => id == "button" ? Child : null;
    public IReadOnlyList<Node> Query(string selector) =>
        Child != null && (selector == null || selector == "button") ? new[] { Child } : Array.Empty<Node>();
    public YioRect WorldRect => default;
    public string Text { get; set; }
    public bool HasClass(string name) => classes.Contains(name);
    public void SetClass(string name, bool enabled)
    {
        if (enabled) classes.Add(name);
        else classes.Remove(name);
    }
    public void ReplaceClass(string oldName, string newName)
    {
        if (classes.Remove(oldName)) classes.Add(newName);
    }
    public EventRegistration SubscribeClick(Action callback)
    {
        Subscriptions++;
        clicked += callback;
        return new EventRegistration(() => clicked -= callback);
    }
    public void Click() => clicked?.Invoke();
    public void Dispose()
    {
        Child?.Dispose();
        clicked = null;
        node.RetirePageElement();
    }
}
