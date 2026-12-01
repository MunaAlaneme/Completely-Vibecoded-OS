//! **Python support** — minimal Python (subset) interpreter for `no_std`.
//! Honest scope: NOT CPython. Supports print/int/str/bool, arithmetic +
//! comparisons + and/or/not, assignment, if/elif/else, while, `for x in
//! range(n)`, `def`/`return`, `#` comments, `len()`. `.py` apps.

#![allow(dead_code)]

extern crate alloc;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone, PartialEq)]
pub enum PyValue { Int(i64), Str(String), Bool(bool), None }

impl PyValue {
    pub fn truthy(&self) -> bool { match self { PyValue::Int(n)=>*n!=0, PyValue::Bool(b)=>*b, PyValue::Str(s)=>!s.is_empty(), PyValue::None=>false } }
    pub fn to_int(&self) -> i64 { match self { PyValue::Int(n)=>*n, PyValue::Bool(b)=>*b as i64, PyValue::Str(s)=>s.trim().parse().unwrap_or(0), PyValue::None=>0 } }
    pub fn display(&self) -> String { match self { PyValue::Int(n)=>n.to_string(), PyValue::Bool(b)=>if *b{"True"}else{"False"}.to_string(), PyValue::Str(s)=>s.clone(), PyValue::None=>"None".to_string() } }
    pub fn type_name(&self) -> &'static str { match self { PyValue::Int(_)=>"int", PyValue::Str(_)=>"str", PyValue::Bool(_)=>"bool", PyValue::None=>"NoneType" } }
}

#[derive(Clone)]
pub struct Func { pub params: Vec<String>, pub body: Vec<String> }

pub struct Interp {
    pub globals: BTreeMap<String, PyValue>,
    pub funcs: BTreeMap<String, Func>,
    pub out: String,
    pub returning: bool,
    pub ret: PyValue,
    pub depth: usize,
}

impl Interp {
    pub fn new() -> Interp { Interp { globals: BTreeMap::new(), funcs: BTreeMap::new(), out: String::new(), returning: false, ret: PyValue::None, depth: 0 } }
    fn print(&mut self, s: &str) { self.out.push_str(s); self.out.push('\n'); crate::serial::write_str(s); crate::serial::write_str("\n"); }
}

pub fn run(script: &str) -> String { let mut it = Interp::new(); let lines: Vec<&str> = script.lines().collect(); exec_block(&lines, 0, lines.len(), &mut it, 0); it.out }

// ---- lexing ---------------------------------------------------------------

fn strip_comment(s: &str) -> &str { s.split('#').next().unwrap_or("").trim_end() }
fn indent_of(s: &str) -> usize { s.len() - s.trim_start().len() }

fn tokenize(s: &str) -> Vec<String> {
    let b = s.as_bytes(); let mut toks = Vec::new(); let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_whitespace() { i += 1; continue; }
        if c=='"'||c=='\'' { let q=c; i+=1; let st=i; while i<b.len()&&b[i] as char!=q { i+=1; } toks.push(format!("S\x00{}", &s[st..i])); i+=1; continue; }
        if c.is_ascii_digit() { let st=i; while i<b.len()&&(b[i].is_ascii_digit()||b[i]==b'.') { i+=1; } toks.push(s[st..i].to_string()); continue; }
        if c.is_alphabetic()||c=='_' { let st=i; while i<b.len()&&(b[i].is_ascii_alphanumeric()||b[i]==b'_') { i+=1; } toks.push(s[st..i].to_string()); continue; }
        let two = if i+1<b.len() { &s[i..i+2] } else { "" };
        match two { "=="|"!="|"<="|">="|"//" => { toks.push(two.to_string()); i+=2; continue; } _=>{} }
        toks.push(c.to_string()); i+=1;
    }
    toks
}

// ---- expression parser ----------------------------------------------------

struct E<'a> { t: Vec<String>, p: usize, it: &'a mut Interp }

impl<'a> E<'a> {
    fn peek(&self)->Option<&str> { self.t.get(self.p).map(|s|s.as_str()) }
    fn eat(&mut self,s:&str)->bool { if self.peek()==Some(s){self.p+=1;true}else{false} }

    fn or(&mut self)->PyValue { let mut v=self.and(); while self.peek()==Some("or"){self.p+=1;let r=self.and();v=PyValue::Bool(v.truthy()||r.truthy());} v }
    fn and(&mut self)->PyValue { let mut v=self.cmp(); while self.peek()==Some("and"){self.p+=1;let r=self.cmp();v=PyValue::Bool(v.truthy()&&r.truthy());} v }
    fn cmp(&mut self)->PyValue {
        let mut v=self.add();
        loop { let op=match self.peek(){Some("==")=>"==",Some("!=")=>"!=",Some("<")=>"<",Some(">")=>">",Some("<=")=>"<=",Some(">=")=>">=",_=>break};
            self.p+=1; let r=self.add();
            v=PyValue::Bool(match op{"=="=>v==r,"!="=>v!=r,"<"=>v.to_int()<r.to_int(),">"=>v.to_int()>r.to_int(),"<="=>v.to_int()<=r.to_int(),">="=>v.to_int()>=r.to_int(),_=>false}); }
        v
    }
    fn add(&mut self)->PyValue { let mut v=self.mul(); loop{ if self.eat("+"){let r=self.mul();v=pyadd(v,r);}else if self.eat("-"){let r=self.mul();v=PyValue::Int(v.to_int()-r.to_int());}else{break;} } v }
    fn mul(&mut self)->PyValue {
        let mut v=self.unary();
        loop{ if self.eat("*"){let r=self.unary();v=PyValue::Int(v.to_int()*r.to_int());}
            else if self.eat("//"){let r=self.unary();let b=r.to_int();v=PyValue::Int(if b==0{0}else{v.to_int()/b});}
            else if self.eat("/"){let r=self.unary();let b=r.to_int();v=PyValue::Int(if b==0{0}else{v.to_int()/b});}
            else if self.eat("%"){let r=self.unary();let b=r.to_int();v=PyValue::Int(if b==0{0}else{v.to_int()%b});}
            else{break;} }
        v
    }
    fn unary(&mut self)->PyValue { if self.eat("-"){PyValue::Int(-self.unary().to_int())} else if self.peek()==Some("not"){self.p+=1;PyValue::Bool(!self.unary().truthy())}else{self.atom()} }
    fn atom(&mut self)->PyValue {
        let t=match self.t.get(self.p).cloned(){Some(t)=>t,None=>return PyValue::None}; self.p+=1;
        if let Some(s)=t.strip_prefix("S\x00"){return PyValue::Str(s.to_string());}
        if t=="("{let v=self.or();self.eat(")");return v;}
        match t.as_str(){
            "True"=>PyValue::Bool(true),"False"=>PyValue::Bool(false),"None"=>PyValue::None,
            "len"=>{ if self.eat("("){let v=self.or();self.eat(")");PyValue::Int(match&v{PyValue::Str(s)=>s.len()as i64,_=>0})}else{PyValue::None} }
            _=>{ if let Ok(n)=t.parse::<i64>(){return PyValue::Int(n);}
                // function call
                if self.peek()==Some("(") { return self.call(&t); }
                self.it.globals.get(&t).cloned().unwrap_or(PyValue::None) }
        }
    }
    fn call(&mut self,name:&str)->PyValue {
        self.eat("("); let mut args=Vec::new();
        if self.peek()!=Some(")") { loop{ args.push(self.or()); if self.eat(","){continue;} break; } }
        self.eat(")");
        let func=self.it.funcs.get(name).cloned();
        match func { None=>PyValue::None, Some(f)=>{
            if self.it.depth>32 { return PyValue::None; }
            // save + bind
            let saved=self.it.globals.clone(); let saved_ret=self.it.ret.clone(); let saved_returning=self.it.returning;
            for (i,p) in f.params.iter().enumerate() { self.it.globals.insert(p.clone(), args.get(i).cloned().unwrap_or(PyValue::None)); }
            self.it.returning=false; self.it.ret=PyValue::None; self.it.depth+=1;
            let bl:Vec<&str>=f.body.iter().map(|s|s.as_str()).collect();
            exec_block(&bl,0,bl.len(),self.it,0);
            self.it.depth-=1;
            let ret=self.it.ret.clone();
            self.it.globals=saved; self.it.ret=saved_ret; self.it.returning=saved_returning;
            ret
        }}
    }
}

fn pyadd(a:PyValue,b:PyValue)->PyValue{ match(&a,&b){(PyValue::Str(x),PyValue::Str(y))=>PyValue::Str(format!("{}{}",x,y)),(PyValue::Str(x),_)=>PyValue::Str(format!("{}{}",x,b.display())),(_,PyValue::Str(y))=>PyValue::Str(format!("{}{}",a.display(),y)),_=>PyValue::Int(a.to_int()+b.to_int())} }

fn eval_expr(s:&str,it:&mut Interp)->PyValue { let mut e=E{t:tokenize(s),p:0,it}; e.or() }

// ---- blocks ---------------------------------------------------------------

fn collect_block(lines:&[&str], i:usize, end:usize, ind:usize)->(Vec<String>,usize) {
    let mut body=Vec::new(); let mut j=i; let mut base:Option<usize>=None;
    while j<end { let raw=lines[j]; let t=strip_comment(raw); if t.trim().is_empty(){j+=1;continue;} let bi=indent_of(raw); if bi<=ind{break;} let strip=base.unwrap_or(bi); if base.is_none(){base=Some(bi);} body.push(raw.get(strip.min(raw.len())..).unwrap_or("").to_string()); j+=1; }
    (body,j)
}

fn exec_block(lines:&[&str], mut i:usize, end:usize, it:&mut Interp, indent:usize)->usize {
    while i<end {
        if it.returning { return i; }
        let raw=lines[i]; let line=strip_comment(raw); if line.trim().is_empty(){i+=1;continue;}
        let ind=indent_of(raw); if ind<indent { break; }
        let t=line.trim();

        // def name(params):
        if t.starts_with("def ")&&t.ends_with(':') {
            let head=&t[4..t.len()-1]; let name=head.split('(').next().unwrap_or("").trim().to_string();
            let inside=head[name.len()..].trim(); let inside=inside.trim_start_matches('(').trim_end_matches(')');
            let params=inside.split(',').filter(|s|!s.trim().is_empty()).map(|s|s.trim().to_string()).collect::<Vec<_>>();
            let (body,next)=collect_block(lines,i+1,end,ind);
            it.funcs.insert(name,Func{params,body}); i=next; continue;
        }

        // if / elif / else
        if let Some(cond)=t.strip_prefix("if ").and_then(|x|x.strip_suffix(':')) {
            let (thenb,mut after)=collect_block(lines,i+1,end,ind); let mut done=false;
            if eval_expr(cond,it).truthy(){ exec_block_ref(&thenb,it); done=true; }
            while after<end {
                let a=strip_comment(lines[after]); if a.trim().is_empty(){after+=1;continue;} if indent_of(lines[after])!=ind{break;}
                let at=a.trim();
                if let Some(ec)=at.strip_prefix("elif ").and_then(|x|x.strip_suffix(':')) { let (b,na)=collect_block(lines,after+1,end,ind); after=na; if !done&&eval_expr(ec,it).truthy(){exec_block_ref(&b,it);done=true;} }
                else if at=="else:" { let (b,na)=collect_block(lines,after+1,end,ind); after=na; if !done{exec_block_ref(&b,it);} break; }
                else { break; }
                if it.returning { return after; }
            }
            i=after; continue;
        }

        // while cond:
        if let Some(cond)=t.strip_prefix("while ").and_then(|x|x.strip_suffix(':')) {
            let (b,next)=collect_block(lines,i+1,end,ind); let mut guard=0;
            while eval_expr(cond,it).truthy()&&guard<100000&&!it.returning { exec_block_ref(&b,it); guard+=1; }
            i=next; continue;
        }

        // for x in range(n):
        if let Some(rest)=t.strip_prefix("for ") {
            if let Some((var,iter))=rest.split_once(" in ") {
                let var=var.trim(); let iter=iter.trim().trim_end_matches(':'); let (b,next)=collect_block(lines,i+1,end,ind);
                let count=if let Some(n)=iter.strip_prefix("range(").and_then(|x|x.strip_suffix(')')){eval_expr(n,it).to_int()}else{0};
                let mut k=0; while k<count.max(0)&&!it.returning { it.globals.insert(var.to_string(),PyValue::Int(k)); exec_block_ref(&b,it); k+=1; }
                i=next; continue;
            }
        }

        // return
        if t=="return" { it.returning=true; it.ret=PyValue::None; return i; }
        if let Some(e)=t.strip_prefix("return ") { let v=eval_expr(e,it); it.returning=true; it.ret=v; return i; }

        // print (multi-arg, space-separated)
        if let Some(args)=t.strip_prefix("print(").and_then(|x|x.strip_suffix(')')) {
            let parts=split_top_commas(args); let mut out=String::new();
            for (k,a) in parts.iter().enumerate() { if k>0 { out.push(' '); } out.push_str(&eval_expr(a.trim(),it).display()); }
            it.print(&out); i+=1; continue;
        }

        // assignment
        if let Some((name,expr))=split_assign(t) { let v=eval_expr(expr,it); it.globals.insert(name.to_string(),v); i+=1; continue; }

        // expression statement
        let _=eval_expr(t,it); i+=1;
    }
    i
}

fn exec_block_ref(body:&[String], it:&mut Interp) { let b:Vec<&str>=body.iter().map(|s|s.as_str()).collect(); exec_block(&b,0,b.len(),it,0); }

fn split_top_commas(s:&str)->Vec<&str> {
    let mut parts=Vec::new(); let b=s.as_bytes(); let mut depth=0; let mut start=0; let mut i=0; let mut q:Option<u8>=None;
    while i<b.len(){ let c=b[i]; if let Some(qc)=q { if c==qc { q=None; } } else { match c { b'"'|b'\''=>q=Some(c), b'('|b'['=>depth+=1, b')'|b']'=>depth-=1, b',' if depth==0=>{ parts.push(&s[start..i]); start=i+1; }, _=>{} } } i+=1; }
    parts.push(&s[start..]); parts
}

fn split_assign(t:&str)->Option<(&str,&str)> {
    let b=t.as_bytes(); let mut i=0;
    while i<b.len(){ if b[i]==b'='{ if (i>0&&b[i-1]==b'=')||(i+1<b.len()&&b[i+1]==b'='){i+=1;continue;} let name=t[..i].trim(); let expr=t[i+1..].trim(); if !name.is_empty()&&name.chars().all(|c|c.is_alphanumeric()||c=='_'){return Some((name,expr));} } i+=1; }
    None
}

// ---- Python app + extern bridge -------------------------------------------

/// A Python `.py` app shipped in the OS.
pub const PYTHON_APP: &str = r#"
# Completely Vibecoded OS - Python app
def fact(n):
    if n <= 1:
        return 1
    return n * fact(n - 1)

print("Hello from Python!")
x = 21
print("x =", x)
print(x * 2)
print("fact(6) =", fact(6))
total = 0
for i in range(5):
    total = total + i
print("sum 0..4 =", total)
"#;

/// Run the bundled Python app.
pub fn run_app() -> String { run(PYTHON_APP) }

/// C-ABI bridge: run Python source from Rust/C/C++.
pub fn goose_python_run(src: &str) -> String { run(src) }
