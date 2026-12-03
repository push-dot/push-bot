-- Local push-be data shaped like fo-mobile's mock (src/mock): the Bots, memories, links and documents
-- the parity capture opens. After that user signs in once: psql -v u="'<user uuid>'" -f scripts/parity/seed.sql
-- bots matching fo-mobile mock names
INSERT INTO bots (id,user_id,kind,company_name,display_name,color,created_at,updated_at) VALUES
 ('b0000000-0000-4000-8000-000000000001',:u,'company','파도AI','파도AI','violet',now()-interval '1 minute',now()-interval '1 minute'),
 ('b0000000-0000-4000-8000-000000000002',:u,'company','모아페이','모아페이','blue',now()-interval '10 minutes',now()-interval '10 minutes'),
 ('b0000000-0000-4000-8000-000000000003',:u,'company','도토리증권','도토리증권','amber',now()-interval '1 hour',now()-interval '1 hour'),
 ('b0000000-0000-4000-8000-000000000004',:u,'company','누리클라우드','누리클라우드','green',now()-interval '1 day',now()-interval '1 day'),
 ('b0000000-0000-4000-8000-000000000005',:u,'company','한빛모빌리티','한빛모빌리티','pink',now()-interval '36 days',now()-interval '36 days'),
 ('b0000000-0000-4000-8000-000000000006',:u,'company','소담헬스','소담헬스','teal',now()-interval '40 days',now()-interval '40 days');
INSERT INTO conversations (id,user_id,title,bot_id,created_at,updated_at)
 SELECT ('c'||substr(id::text,2))::uuid,user_id,display_name,id,created_at,updated_at FROM bots WHERE id::text LIKE 'b0000000%';
INSERT INTO messages (id,user_id,conversation_id,role,text,created_at) VALUES
 (gen_random_uuid(),:u,'c0000000-0000-4000-8000-000000000002','assistant','안녕하세요. 모아페이 Bot이에요. 이 회사 백엔드 엔지니어 공고를 기준으로 서류를 챙길게요.',now()-interval '30 minutes'),
 (gen_random_uuid(),:u,'c0000000-0000-4000-8000-000000000002','user','좋아요. 첫 번째부터 고쳐서 Push 프로필로 보여 주세요',now()-interval '20 minutes'),
 (gen_random_uuid(),:u,'c0000000-0000-4000-8000-000000000002','assistant','결제 승인 경력 문단을 고쳤어요. 확인해 주세요.',now()-interval '10 minutes'),
 (gen_random_uuid(),:u,'c0000000-0000-4000-8000-000000000004','assistant','자기소개서 초안 v2를 만들었어요',now()-interval '1 day'),
 (gen_random_uuid(),:u,'c0000000-0000-4000-8000-000000000005','assistant','면접 예상 질문 12개를 정리했어요',now()-interval '36 days'),
 (gen_random_uuid(),:u,'c0000000-0000-4000-8000-000000000006','assistant','지원 동기 문단을 줄였어요',now()-interval '40 days');
INSERT INTO user_memories (id,user_id,text,created_at,updated_at) VALUES
 (gen_random_uuid(),:u,'주 2일 이상 재택근무를 원해요.','2026-11-24','2026-11-24'),
 (gen_random_uuid(),:u,'TypeScript와 React Native를 주로 써요.','2026-11-21','2026-11-21'),
 (gen_random_uuid(),:u,'50명 이하 스타트업을 선호해요.','2026-11-12','2026-11-12');
INSERT INTO user_links (id,user_id,kind,url,title) VALUES
 (gen_random_uuid(),:u,'github','https://github.com/cyjoon68','github.com/cyjoon68'),
 (gen_random_uuid(),:u,'portfolio','https://seojun.dev','seojun.dev'),
 (gen_random_uuid(),:u,'other','https://linkedin.com/in/seojun','linkedin.com');
INSERT INTO documents (id,user_id,title,kind,template,created_by_bot_id,created_at,updated_at) VALUES
 (gen_random_uuid(),:u,'모아페이_지원동기_초안','cover_letter','plain','b0000000-0000-4000-8000-000000000002',now()-interval '3 hours',now()-interval '3 hours'),
 (gen_random_uuid(),:u,'김서준_백엔드_이력서','resume','plain',NULL,now()-interval '2 days',now()-interval '2 days'),
 (gen_random_uuid(),:u,'경력기술서_2026','career_description','plain',NULL,now()-interval '3 days',now()-interval '3 days'),
 (gen_random_uuid(),:u,'포트폴리오_결제시스템','portfolio','plain',NULL,now()-interval '5 days',now()-interval '5 days');
-- Applications hang off the user's own jobs (applications.job_id -> jobs.id): four, as fo-mobile's 내 활동 shows.
INSERT INTO jobs (id,user_id,company,title,source_kind,source_text) VALUES
 ('d0000000-0000-4000-8000-000000000001',:u,'모아페이','백엔드 엔지니어 (Kotlin·Spring)','text','x'),
 ('d0000000-0000-4000-8000-000000000002',:u,'도토리증권','서버 개발자 (Go)','text','x'),
 ('d0000000-0000-4000-8000-000000000003',:u,'별빛게임즈','DevOps 엔지니어','text','x'),
 ('d0000000-0000-4000-8000-000000000004',:u,'라온헬스','백엔드 개발자 (Java)','text','x');
INSERT INTO applications (id,user_id,job_id,company,title,stage,applied_at)
 SELECT gen_random_uuid(),:u,id,company,title,stage,now()-interval '3 days'
 FROM jobs JOIN (VALUES ('모아페이','INTERVIEW'),('도토리증권','APPLIED'),('별빛게임즈','APPLIED'),('라온헬스','OFFER')) AS s(c,stage) ON s.c = jobs.company
 WHERE jobs.user_id = :u;
